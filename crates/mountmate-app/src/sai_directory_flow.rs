use crate::i18n::Locale;
use crate::sai_directory_reuse::{self, Binding};
use crate::ui::components::{StatusTone, hairline, sai_micro_badge, status_dot};
use crate::ui::svg_icons::{Icon, IconTone, icon, sai_mountmate_logo};
use crate::ui::theme;
use crate::{sai_directory_open, sai_setup};
use iced::widget::{Space, button, column, container, row, text};
use iced::{Center, Element, Fill, Length, Task};
use mountmate_core::{connection::ConnectionDraft, model::ServerConfig};
use mountmate_core::{paths::AppPaths, sai_directory::SaiDirectory};
use mountmate_platform::DirectoryDispatch;
use mountmate_sai::{Client, Error, Login, Session};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub(super) enum Message {
    LoginStarted(u64, Result<Box<(Client, Login)>, Error>),
    Authorized(u64, Result<Arc<Session>, Error>),
    BrowserOpened(u64, bool),
    Opened(
        u64,
        Result<sai_directory_open::OpenResult, sai_directory_open::OpenError>,
    ),
    Reused(
        u64,
        Box<Binding>,
        Result<bool, sai_directory_open::OpenError>,
    ),
    Configure(u64, Option<String>),
    UseMapping(u64, String),
    Browser(u64),
    Cancel(u64),
    SignOut(u64),
    Dismiss(u64),
}

enum Phase {
    EditorLogin(u64),
    Starting,
    Authorizing(Box<Login>),
    Opening,
    NeedsMapping(Box<sai_directory_open::MappingRecovery>),
    Editing,
}

struct Request {
    directory: SaiDirectory,
    active: Arc<DirectoryDispatch>,
    phase: Phase,
    signed_in: bool,
    selected_mapping: Option<String>,
}

#[derive(Default)]
pub(super) struct State {
    generation: u64,
    session: Option<Arc<Session>>,
    bindings: Vec<Binding>,
    request: Option<Request>,
    authorization: Option<iced::task::Handle>,
    browser_failed: bool,
    notice: Option<Result<(), String>>,
    workers: usize,
    exiting: bool,
}

impl State {
    pub(super) fn begin(
        &mut self,
        directory: SaiDirectory,
        paths: &AppPaths,
        editor_login: Option<u64>,
    ) -> Task<Message> {
        if self.exiting
            || self
                .request
                .as_ref()
                .is_some_and(|r| r.directory == directory)
        {
            return Task::none();
        }
        self.clear_request();
        self.request = Some(Request {
            directory,
            active: Arc::new(DirectoryDispatch::default()),
            phase: editor_login.map_or(Phase::Starting, Phase::EditorLogin),
            signed_in: editor_login.is_some(),
            selected_mapping: None,
        });
        if editor_login.is_some() {
            Task::none()
        } else {
            self.open(paths)
        }
    }

    pub(super) fn remember(&mut self, session: Arc<Session>) {
        self.bindings.clear();
        self.session = Some(session);
    }

    pub(super) fn can_reuse(&self, directory: &SaiDirectory) -> bool {
        self.bindings
            .iter()
            .any(|binding| binding.matches(directory, None))
    }

    pub(super) fn needs_attention(&self) -> bool {
        self.notice.is_some()
            || self.request.as_ref().is_some_and(|request| {
                matches!(
                    request.phase,
                    Phase::Starting | Phase::Authorizing(_) | Phase::NeedsMapping(_)
                )
            })
    }

    pub(super) fn succeeded(&self, message: &Message) -> bool {
        matches!(message, Message::Opened(id, Ok(sai_directory_open::OpenResult::Opened(_)))
            | Message::Reused(id, _, Ok(true)) if *id == self.generation)
    }

    pub(super) fn configuration_shortcut(&self) -> Option<Message> {
        let Phase::NeedsMapping(recovery) = &self.request.as_ref()?.phase else {
            return None;
        };
        (recovery.targets.is_empty() && recovery.connections.len() <= 1).then(|| {
            Message::Configure(
                self.generation,
                recovery.connections.first().map(|(id, _)| id.clone()),
            )
        })
    }

    pub(super) fn configuration(
        &mut self,
        message: &Message,
        servers: &[ServerConfig],
    ) -> Option<ConnectionDraft> {
        let Message::Configure(id, connection) = message else {
            return None;
        };
        if *id != self.generation {
            return None;
        }
        let request = self.request.as_mut()?;
        let Phase::NeedsMapping(recovery) = &request.phase else {
            return None;
        };
        let draft = recovery.draft(servers, connection.as_deref())?;
        request.phase = Phase::Editing;
        request.selected_mapping = None;
        Some(draft)
    }

    pub(super) fn configuration_requested(&self, message: &Message) -> bool {
        matches!(message, Message::Configure(id, _) if *id == self.generation
            && self.request.as_ref().is_some_and(|request| matches!(request.phase, Phase::NeedsMapping(_))))
    }

    pub(super) fn connection_saved(&mut self, paths: &AppPaths) -> Task<Message> {
        if self
            .request
            .as_ref()
            .is_some_and(|request| matches!(request.phase, Phase::Editing))
        {
            self.open(paths)
        } else {
            Task::none()
        }
    }

    pub(super) fn cancel_editor(&mut self) {
        if self.editing() {
            self.cancel_request();
        }
    }

    pub(super) fn editing(&self) -> bool {
        self.request
            .as_ref()
            .is_some_and(|request| matches!(request.phase, Phase::Editing))
    }

    pub(super) fn editor_login(&self) -> Option<u64> {
        match self.request.as_ref().map(|request| &request.phase) {
            Some(Phase::EditorLogin(id)) => Some(*id),
            _ => None,
        }
    }

    pub(super) fn follow_editor(
        &mut self,
        editor: &sai_setup::State,
        paths: &AppPaths,
    ) -> Task<Message> {
        if let Some(id) = self.editor_login()
            && editor.pending_login() != Some(id)
        {
            if let Some(session) = editor.authorized_session(id) {
                self.remember(session);
                return self.open(paths);
            }
            // The original sign-in ended or was replaced; leave its feedback visible.
            self.clear_request();
        }
        Task::none()
    }

    pub(super) fn signing_out(&self, message: &Message) -> bool {
        matches!(message, Message::SignOut(id) if *id == self.generation)
    }

    pub(super) fn forget(&mut self) {
        self.clear_request();
        self.session = None;
        self.bindings.clear();
    }

    pub(super) fn cancel_request(&mut self) {
        self.clear_request();
        self.bindings.clear();
    }

    fn clear_request(&mut self) {
        if let Some(request) = self.request.take() {
            request.active.cancel();
        }
        if let Some(handle) = self.authorization.take() {
            handle.abort();
        }
        self.generation = self.generation.wrapping_add(1);
        self.browser_failed = false;
        self.notice = None;
    }

    pub(super) fn request_exit(&mut self) -> bool {
        self.forget();
        self.exiting = true;
        self.ready_to_exit()
    }

    pub(super) fn ready_to_exit(&self) -> bool {
        self.exiting && self.workers == 0
    }

    pub(super) fn cleanup_failed(message: &Message) -> bool {
        matches!(
            message,
            Message::Opened(_, Err(sai_directory_open::OpenError::Cleanup))
        )
    }

    fn sign_in(&mut self) -> Task<Message> {
        let Some(request) = self.request.as_mut() else {
            return Task::none();
        };
        request.signed_in = true;
        request.phase = Phase::Starting;
        self.session = None;
        self.bindings.clear();
        let generation = self.generation;
        let (task, handle) = Task::perform(sai_setup::start_device_login(true), move |result| {
            Message::LoginStarted(generation, result)
        })
        .abortable();
        self.authorization = Some(handle.abort_on_drop());
        task
    }

    fn open(&mut self, paths: &AppPaths) -> Task<Message> {
        let Some(request) = self.request.as_mut() else {
            return Task::none();
        };
        request.phase = Phase::Opening;
        // A superseded operation may still own a mount it must remove.
        if self.workers != 0 {
            return Task::none();
        }
        let generation = self.generation;
        if let Some(index) = self.bindings.iter().position(|binding| {
            binding.matches(&request.directory, request.selected_mapping.as_deref())
        }) {
            let binding = self.bindings.remove(index);
            let original = binding.clone();
            self.workers += 1;
            return Task::perform(
                sai_directory_reuse::open(
                    binding,
                    request.directory.clone(),
                    paths.clone(),
                    crate::application_root(),
                    request.active.clone(),
                ),
                move |result| Message::Reused(generation, Box::new(original.clone()), result),
            );
        }
        let Some(session) = self.session.clone() else {
            return self.sign_in();
        };
        self.workers += 1;
        Task::perform(
            sai_directory_open::open(
                session,
                request.directory.clone(),
                paths.clone(),
                crate::application_root(),
                request.active.clone(),
                request.selected_mapping.clone(),
            ),
            move |result| Message::Opened(generation, result),
        )
    }

    fn finish(&mut self, result: Result<(), String>) {
        self.clear_request();
        self.notice = result.err().map(Err);
    }

    fn remember_binding(&mut self, binding: Binding) {
        if let Some(request) = &self.request {
            self.bindings
                .retain(|saved| !saved.matches(&request.directory, None));
        }
        self.bindings.push(binding);
    }

    fn browser(&self, login: &Login) -> Task<Message> {
        let generation = self.generation;
        Task::perform(
            sai_setup::open_login_page(login.verification_url().into()),
            move |ok| Message::BrowserOpened(generation, ok),
        )
    }

    pub(super) fn update(
        &mut self,
        message: Message,
        paths: &AppPaths,
        locale: Locale,
    ) -> Task<Message> {
        match message {
            Message::LoginStarted(id, result) if id == self.generation => match result {
                Ok(started) => {
                    let (client, login) = *started;
                    let browser = self.browser(&login);
                    let Some(request) = self.request.as_mut() else {
                        return Task::none();
                    };
                    request.phase = Phase::Authorizing(Box::new(login.clone()));
                    let (poll, handle) = Task::perform(
                        sai_setup::finish_device_login(client, login),
                        move |result| Message::Authorized(id, result),
                    )
                    .abortable();
                    self.authorization = Some(handle.abort_on_drop());
                    return Task::batch([browser, poll]);
                }
                Err(error) => self.finish(Err(sai_setup::error_text(error, locale))),
            },
            Message::Authorized(id, result) if id == self.generation => {
                self.authorization = None;
                match result {
                    Ok(session) => {
                        self.remember(session);
                        return self.open(paths);
                    }
                    Err(error) => self.finish(Err(sai_setup::error_text(error, locale))),
                }
            }
            Message::Opened(id, result) => {
                self.workers -= 1;
                if id != self.generation {
                    if self
                        .request
                        .as_ref()
                        .is_some_and(|r| matches!(r.phase, Phase::Opening))
                    {
                        return self.open(paths);
                    }
                    return Task::none();
                }
                if matches!(result, Err(sai_directory_open::OpenError::SignedOut)) {
                    self.session = None;
                    if self.request.as_ref().is_some_and(|r| !r.signed_in) {
                        return self.sign_in();
                    }
                }
                match result {
                    Ok(sai_directory_open::OpenResult::NeedsMapping(recovery)) => {
                        if let Some(request) = self.request.as_mut() {
                            request.phase = Phase::NeedsMapping(recovery);
                        }
                    }
                    Ok(sai_directory_open::OpenResult::Opened(binding)) => {
                        self.remember_binding(*binding);
                        self.finish(Ok(()));
                    }
                    Err(error) => self.finish(Err(error.message(locale))),
                }
            }
            Message::Reused(id, binding, result) => {
                self.workers -= 1;
                if id != self.generation {
                    if self
                        .request
                        .as_ref()
                        .is_some_and(|request| matches!(request.phase, Phase::Opening))
                    {
                        return self.open(paths);
                    }
                    return Task::none();
                }
                match result {
                    Ok(true) => {
                        self.remember_binding(*binding);
                        self.finish(Ok(()));
                    }
                    Ok(false) => return self.open(paths),
                    Err(error) => self.finish(Err(error.message(locale))),
                }
            }
            Message::UseMapping(id, target) if id == self.generation => {
                if let Some(request) = self.request.as_mut()
                    && let Phase::NeedsMapping(recovery) = &request.phase
                    && recovery.targets.iter().any(|(saved, _)| saved == &target)
                {
                    request.selected_mapping = Some(target);
                    return self.open(paths);
                }
            }
            Message::Browser(id) if id == self.generation => {
                if let Some(Request {
                    phase: Phase::Authorizing(login),
                    ..
                }) = &self.request
                {
                    return self.browser(login);
                }
            }
            Message::BrowserOpened(id, ok) if id == self.generation => self.browser_failed = !ok,
            Message::Cancel(id) if id == self.generation => self.cancel_request(),
            Message::SignOut(id) if id == self.generation => self.forget(),
            Message::Dismiss(id) if id == self.generation => self.notice = None,
            _ => {}
        }
        Task::none()
    }

    pub(super) fn view(&self, locale: Locale, dark: bool) -> Option<Element<'_, Message>> {
        if self
            .request
            .as_ref()
            .is_some_and(|request| matches!(request.phase, Phase::Editing))
        {
            return None;
        }
        let tr = |en, zh| if locale == Locale::English { en } else { zh };
        let id = self.generation;

        if self.notice.is_none()
            && matches!(
                self.request.as_ref().map(|request| &request.phase),
                Some(Phase::EditorLogin(_))
            )
        {
            let banner = container(
                row![
                    sai_micro_badge(),
                    status_dot(StatusTone::Busy),
                    text(tr(
                        "Directory will open after sign-in.",
                        "登录后将打开目录。"
                    ))
                    .size(13),
                    Space::new().width(Fill),
                    button(
                        text(tr("Cancel directory open", "取消打开"))
                            .size(12)
                            .font(theme::font_medium()),
                    )
                    .padding([5, 12])
                    .style(theme::button_secondary)
                    .on_press(Message::Cancel(id)),
                ]
                .spacing(10)
                .align_y(Center),
            )
            .padding([10, 16])
            .width(Fill)
            .style(theme::subtle_panel);

            return Some(column![banner, hairline()].width(Fill).into());
        }

        let brand_logo = container(sai_mountmate_logo(36.0, dark))
            .width(Length::Fixed(44.0))
            .height(Length::Fixed(44.0))
            .center_x(Length::Fixed(44.0))
            .center_y(Length::Fixed(44.0))
            .style(|t| theme::logo_tile(t, 10.0));

        let header = row![
            brand_logo,
            column![
                text(tr("Open SAI directory", "打开 SAI 目录"))
                    .size(17)
                    .font(theme::font_semibold()),
                text(tr("SAI Parallel Storage", "SAI 超算存储"))
                    .size(12)
                    .style(theme::text_muted),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Center);

        let mut content = column![header, hairline()].spacing(14);

        if let Some(notice) = &self.notice {
            match notice {
                Ok(()) => {
                    content = content.push(
                        row![
                            icon(Icon::Check, 16.0, IconTone::Success),
                            text(tr("Directory opened.", "已打开目录。"))
                                .size(13)
                                .font(theme::font_medium()),
                        ]
                        .spacing(8)
                        .align_y(Center),
                    );
                }
                Err(error) => {
                    content = content.push(
                        container(text(error.as_str()).size(13).style(theme::text_danger))
                            .padding([10, 12])
                            .width(Fill)
                            .style(theme::error_callout),
                    );
                }
            }
            let mut actions = row![
                button(
                    text(tr("Close", "关闭"))
                        .size(13)
                        .font(theme::font_medium()),
                )
                .padding([7, 16])
                .style(theme::button_primary)
                .on_press(Message::Dismiss(id)),
            ]
            .spacing(8)
            .align_y(Center);
            if self.session.is_some() {
                actions = actions.push(
                    button(
                        text(tr("Sign out of SAI", "退出 SAI 登录"))
                            .size(13)
                            .font(theme::font_medium()),
                    )
                    .padding([7, 12])
                    .style(theme::button_ghost)
                    .on_press(Message::SignOut(id)),
                );
            }
            content = content.push(actions);
        } else {
            let mut actions = row![].spacing(8).align_y(Center);
            match &self.request.as_ref()?.phase {
                Phase::EditorLogin(_) => unreachable!("handled above"),
                Phase::Editing => unreachable!("connection editor is visible"),
                Phase::NeedsMapping(recovery) => {
                    let subpath = self.request.as_ref()?.directory.subpath();
                    let full_path = if subpath.is_empty() {
                        recovery.grant.root.path.clone()
                    } else {
                        format!(
                            "{}/{}",
                            recovery.grant.root.path.trim_end_matches('/'),
                            subpath
                        )
                    };
                    content = content.push(
                        container(
                            column![
                                text(&recovery.grant.root.display_name)
                                    .size(14)
                                    .font(theme::font_semibold()),
                                text(full_path)
                                    .size(12)
                                    .font(iced::Font::MONOSPACE)
                                    .style(theme::text_secondary),
                            ]
                            .spacing(5),
                        )
                        .padding([10, 12])
                        .width(Fill)
                        .style(theme::subtle_panel),
                    );
                    if recovery.targets.is_empty() {
                        content = content.push(text(tr(
                            "Choose where to save this directory.",
                            "选择保存此目录的连接。",
                        )));
                        for (connection, label) in &recovery.connections {
                            content = content.push(
                                button(text(label))
                                    .padding([9, 14])
                                    .width(Fill)
                                    .style(theme::button_secondary)
                                    .on_press(Message::Configure(id, Some(connection.clone()))),
                            );
                        }
                        content = content.push(
                            button(tr("Set up a new connection", "配置新连接"))
                                .padding([9, 14])
                                .width(Fill)
                                .style(theme::button_secondary)
                                .on_press(Message::Configure(id, None)),
                        );
                    } else {
                        content = content.push(text(tr(
                            "Choose the saved mount to open.",
                            "选择要打开的已保存挂载。",
                        )));
                        for (target, label) in &recovery.targets {
                            content = content.push(
                                button(text(label))
                                    .padding([9, 14])
                                    .width(Fill)
                                    .style(theme::button_secondary)
                                    .on_press(Message::UseMapping(id, target.clone())),
                            );
                        }
                    }
                }
                Phase::Starting => {
                    content = content.push(
                        row![
                            status_dot(StatusTone::Busy),
                            text(tr("Starting sign-in…", "正在发起登录…"))
                                .size(13)
                                .style(theme::text_secondary),
                        ]
                        .spacing(8)
                        .align_y(Center),
                    );
                }
                Phase::Opening => {
                    content = content.push(
                        row![
                            status_dot(StatusTone::Busy),
                            text(tr("Opening directory…", "正在打开目录…"))
                                .size(13)
                                .style(theme::text_secondary),
                        ]
                        .spacing(8)
                        .align_y(Center),
                    );
                }
                Phase::Authorizing(login) => {
                    content = content.push(
                        text(tr(
                            "Sign in to SAI in your browser.",
                            "请在浏览器登录 SAI。",
                        ))
                        .size(13)
                        .style(theme::text_secondary),
                    );
                    if self.browser_failed || !login.has_complete_verification_url() {
                        let manual_card = container(
                            column![
                                text(login.manual_verification_url())
                                    .size(12)
                                    .style(theme::text_secondary),
                                text(login.user_code())
                                    .size(20)
                                    .font(theme::font_mono_semibold()),
                            ]
                            .spacing(6),
                        )
                        .padding([10, 14])
                        .width(Fill)
                        .style(theme::subtle_panel);
                        content = content.push(manual_card);
                    }
                    actions = actions.push(
                        button(
                            text(tr("Open sign-in page", "打开登录页"))
                                .size(13)
                                .font(theme::font_medium()),
                        )
                        .padding([7, 16])
                        .style(theme::button_primary)
                        .on_press(Message::Browser(id)),
                    );
                }
            }
            actions = actions.push(
                button(
                    text(tr("Cancel", "取消"))
                        .size(13)
                        .font(theme::font_medium()),
                )
                .padding([7, 14])
                .style(theme::button_secondary)
                .on_press(Message::Cancel(id)),
            );
            content = content.push(actions);
        }

        let card = container(content)
            .padding(24)
            .max_width(480)
            .width(Fill)
            .style(theme::card);

        Some(
            container(card)
                .padding(24)
                .width(Fill)
                .height(Fill)
                .center_x(Fill)
                .center_y(Fill)
                .style(theme::canvas)
                .into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory(name: &str) -> SaiDirectory {
        SaiDirectory::from_uri(&format!(
            "ssh-mountmate://open?site=example&root={}&subpath={name}",
            "a".repeat(64)
        ))
        .unwrap()
    }

    #[test]
    fn replacement_cancels_old_authorization_and_ignores_stale_ui_messages() {
        let paths = AppPaths::discover();
        let mut flow = State::default();
        let first = directory("first");
        let _ = flow.begin(first.clone(), &paths, None);
        let old = flow.generation;
        let fence = flow.request.as_ref().unwrap().active.clone();
        let _ = flow.begin(first, &paths, None);
        assert_eq!(flow.generation, old);
        let _ = flow.begin(directory("second"), &paths, None);
        assert!(fence.is_cancelled());
        let _ = flow.update(Message::Cancel(old), &paths, Locale::English);
        let _ = flow.update(
            Message::Authorized(old, Err(Error::Denied)),
            &paths,
            Locale::English,
        );
        assert_eq!(
            flow.request.as_ref().unwrap().directory,
            directory("second")
        );
        assert!(flow.authorization.is_some());
        let _ = flow.update(Message::Cancel(flow.generation), &paths, Locale::English);
        assert!(flow.request.is_none() && flow.authorization.is_none() && flow.session.is_none());
    }

    #[test]
    fn directory_waits_for_the_original_editor_sign_in() {
        let paths = AppPaths::discover();
        let draft = mountmate_core::connection::ConnectionDraft::default();
        let mut editor = sai_setup::State::default();
        let _ = editor.update(
            sai_setup::Message::Start,
            &paths.data_dir,
            Locale::English,
            &draft,
        );
        let attempt = editor.pending_login().unwrap();
        let mut flow = State::default();
        let _ = flow.begin(directory("one"), &paths, Some(attempt));
        let _ = flow.begin(directory("two"), &paths, Some(attempt));
        let _ = flow.follow_editor(&editor, &paths);
        assert_eq!(flow.editor_login(), Some(attempt));
        assert_eq!(flow.request.as_ref().unwrap().directory, directory("two"));
        assert!(flow.authorization.is_none());
        let _ = flow.update(Message::Cancel(flow.generation), &paths, Locale::English);
        assert!(flow.request.is_none());
        assert_eq!(editor.pending_login(), Some(attempt));

        let _ = flow.begin(directory("three"), &paths, editor.pending_login());
        editor.reset();
        let _ = editor.update(
            sai_setup::Message::Start,
            &paths.data_dir,
            Locale::English,
            &draft,
        );
        let _ = flow.follow_editor(&editor, &paths);
        assert!(editor.pending_login().is_some_and(|id| id != attempt));
        assert!(flow.request.is_none());
    }

    #[test]
    fn an_expired_cached_session_prompts_only_once_for_this_request() {
        let paths = AppPaths::discover();
        let mut flow = State {
            request: Some(Request {
                directory: directory("expired"),
                active: Arc::new(DirectoryDispatch::default()),
                phase: Phase::Opening,
                signed_in: false,
                selected_mapping: None,
            }),
            workers: 1,
            ..Default::default()
        };
        let id = flow.generation;
        let expired = || Message::Opened(id, Err(sai_directory_open::OpenError::SignedOut));
        let _ = flow.update(expired(), &paths, Locale::English);
        assert!(
            flow.request
                .as_ref()
                .is_some_and(|request| request.signed_in)
        );
        assert!(flow.authorization.is_some());

        // A failure after the resumed attempt must end the original request.
        flow.workers = 1;
        let _ = flow.update(expired(), &paths, Locale::English);
        assert!(flow.request.is_none() && flow.authorization.is_none());
        assert!(matches!(flow.notice, Some(Err(_))));
    }

    #[test]
    fn exit_waits_for_started_directory_work_to_return() {
        let paths = AppPaths::discover();
        let mut flow = State::default();
        let _ = flow.begin(directory("one"), &paths, None);
        let id = flow.generation;
        let active = flow.request.as_ref().unwrap().active.clone();
        flow.workers = 1;
        assert!(!flow.request_exit());
        assert!(active.is_cancelled());
        let _ = flow.begin(directory("two"), &paths, None);
        assert!(flow.request.is_none());
        let _ = flow.update(
            Message::Opened(id, Err(sai_directory_open::OpenError::Cancelled)),
            &paths,
            Locale::English,
        );
        assert!(flow.ready_to_exit());
    }

    #[test]
    fn cancelling_connection_edit_cannot_resume_the_old_directory_after_another_save() {
        let paths = AppPaths::discover();
        let active = Arc::new(DirectoryDispatch::default());
        let mut flow = State {
            request: Some(Request {
                directory: directory("original"),
                active: active.clone(),
                phase: Phase::Editing,
                signed_in: true,
                selected_mapping: None,
            }),
            ..State::default()
        };
        let original = flow.generation;
        flow.cancel_editor();
        assert!(active.is_cancelled());
        assert!(!flow.editing() && flow.request.is_none());
        let _ = flow.connection_saved(&paths);
        assert!(flow.request.is_none() && flow.workers == 0);
        let _ = flow.begin(directory("replacement"), &paths, None);
        assert!(
            flow.configuration(&Message::Configure(original, None), &[])
                .is_none()
        );
        assert_eq!(
            flow.request.as_ref().unwrap().directory,
            directory("replacement")
        );
    }
}
