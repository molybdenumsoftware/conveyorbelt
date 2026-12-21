#[test_macro::apply]
mod for_macro {
    use std::{
        env,
        fs::Permissions,
        os::unix::fs::{PermissionsExt, symlink},
    };

    use chromiumoxide::cdp::browser_protocol::{
        browser::{GetWindowBoundsParams, GetWindowForTargetParams},
        network::EventResponseReceived,
        system_info::GetProcessInfoParams,
        target::GetTargetsParams,
    };
    use futures::StreamExt as _;
    use indoc::{formatdoc, indoc};
    use rustix::process::{Pid, Signal, kill_process};
    use test_util::{Fixture, HtmlPage, Script};
    use tokio::fs;
    use tracing::info;

    const LN_EXE: &str = env!("LN_EXE");
    const UNLINK_EXE: &str = env!("UNLINK_EXE");

    async fn fixture() -> anyhow::Result<Fixture> {
        Fixture::init(env!("CARGO_BIN_EXE_conveyorbelt")).await
    }

    #[tokio::test]
    async fn page_content_is_served() {
        let fixture = fixture().await.unwrap();

        fixture.write_file(".gitignore", "/out").await.unwrap();
        fixture
            .write_file(
                "src/foo.html",
                HtmlPage::default().title("some page").to_string(),
            )
            .await
            .unwrap();

        let build_command = Script::copying("src", "out")
            .into_executable()
            .await
            .unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        let browser = subject.connect_to_browser().await.unwrap();
        subject.wait_build_success().await.unwrap();

        let title = browser
            .new_page(subject.url("/foo.html").await.unwrap())
            .await
            .unwrap()
            .wait_for_navigation()
            .await
            .unwrap()
            .get_title()
            .await
            .unwrap()
            .unwrap();

        assert_eq!(title, "some page");
    }

    #[tokio::test]
    async fn default_404_page() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();

        let mut subject = fixture
            .spawn_subject(["missing", "--", &noop])
            .await
            .unwrap();
        let browser = subject.connect_to_browser().await.unwrap();
        let page = browser.new_page("about:blank").await.unwrap();

        let mut responses = page
            .event_listener::<EventResponseReceived>()
            .await
            .unwrap();

        page.goto(subject.url("/nope.html").await.unwrap())
            .await
            .unwrap();
        let response_status = responses.next().await.unwrap().response.status;
        assert_eq!(response_status, 404);
    }

    #[tokio::test]
    async fn browser_is_launched() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        subject.connect_to_browser().await.unwrap();
    }

    #[tokio::test]
    async fn when_browser_terminates() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();

        subject.wait_browser_spawned().await.unwrap();
        let browser = subject.connect_to_browser().await.unwrap();

        let browser_pid = browser
            .execute(GetProcessInfoParams {})
            .await
            .unwrap()
            .process_info
            .first()
            .unwrap()
            .id;

        subject.wait_stderr("reloaded page").await.unwrap();
        kill_process(Pid::from_raw(browser_pid as i32).unwrap(), Signal::INT).unwrap();
        fixture.write_file("trigger", "").await.unwrap();
        let exit_status = subject.wait().await.unwrap();
        assert_eq!(exit_status.code(), Some(1));
    }

    #[tokio::test]
    async fn browser_logs() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        subject.wait_stderr(":WARNING:").await.unwrap();
    }

    #[tokio::test]
    async fn launched_browser_has_one_page() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        let browser = subject.connect_to_browser().await.unwrap();

        subject.wait_stderr("browser: page closed: ").await.unwrap();

        let target_infos = browser
            .execute(GetTargetsParams { filter: None })
            .await
            .unwrap();

        info!("{:?}", target_infos.target_infos);

        let actual = target_infos
            .target_infos
            .iter()
            .filter(|target| target.r#type == "page")
            .count();

        assert_eq!(actual, 1);
    }

    #[tokio::test]
    async fn launched_browser_has_head() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        let browser = subject.connect_to_browser().await.unwrap();
        let page = browser.new_page("about:blank").await.unwrap();
        let user_agent = page.evaluate("navigator.userAgent").await.unwrap();

        let Some(serde_json::Value::String(user_agent)) = user_agent.value() else {
            panic!();
        };

        assert!(!user_agent.contains("HeadlessChrome"), "{user_agent}");
    }

    #[tokio::test]
    async fn custom_404_page() {
        let fixture = fixture().await.unwrap();

        fixture.write_file(".gitignore", "/out").await.unwrap();
        fixture
            .write_file(
                "src/404.html",
                HtmlPage::default().title("ain't found").to_string(),
            )
            .await
            .unwrap();

        let build_command = Script::copying("src", "out")
            .into_executable()
            .await
            .unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();

        let browser = subject.connect_to_browser().await.unwrap();
        let page = browser.new_page("about:blank").await.unwrap();

        let mut responses = page
            .event_listener::<EventResponseReceived>()
            .await
            .unwrap();

        page.goto(subject.url("/nope.html").await.unwrap())
            .await
            .unwrap();
        let response_status = responses.next().await.unwrap().response.status;
        assert_eq!(response_status, 404);
        let title = page.get_title().await.unwrap().unwrap();
        assert_eq!(title, "ain't found");
    }

    #[tokio::test]
    async fn html_extension_can_be_omitted() {
        let fixture = fixture().await.unwrap();
        fixture.write_file(".gitignore", "/out").await.unwrap();

        fixture
            .write_file(
                "src/foo.html",
                HtmlPage::default()
                    .title("I can haz pretty path")
                    .to_string(),
            )
            .await
            .unwrap();

        let build_command = Script::copying("src", "out")
            .into_executable()
            .await
            .unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        let browser = subject.connect_to_browser().await.unwrap();

        let title = browser
            .new_page(subject.url("/foo").await.unwrap())
            .await
            .unwrap()
            .wait_for_navigation()
            .await
            .unwrap()
            .get_title()
            .await
            .unwrap()
            .unwrap();

        assert_eq!(title, "I can haz pretty path");
    }

    #[tokio::test]
    async fn index_html() {
        let fixture = fixture().await.unwrap();
        fixture.write_file(".gitignore", "/out").await.unwrap();

        fixture
            .write_file(
                "src/index.html",
                HtmlPage::default().title("I am root").to_string(),
            )
            .await
            .unwrap();

        let build_command = Script::copying("src", "out")
            .into_executable()
            .await
            .unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        let browser = subject.connect_to_browser().await.unwrap();

        let title = browser
            .new_page(subject.url("/").await.unwrap())
            .await
            .unwrap()
            .wait_for_navigation()
            .await
            .unwrap()
            .get_title()
            .await
            .unwrap()
            .unwrap();

        assert_eq!(title, "I am root");
    }

    #[tokio::test]
    async fn mime_types() {
        let fixture = fixture().await.unwrap();
        fixture.write_file(".gitignore", "/out").await.unwrap();

        fixture
            .write_file(
                "src/file.html",
                HtmlPage::default().title("I'm a page").to_string(),
            )
            .await
            .unwrap();

        fixture
            .write_file(
                "src/file.txt",
                HtmlPage::default().title("I am text").to_string(),
            )
            .await
            .unwrap();

        let build_command = Script::copying("src", "out")
            .into_executable()
            .await
            .unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        let browser = subject.connect_to_browser().await.unwrap();
        let page = browser.new_page("about:blank").await.unwrap();

        let mut responses = page
            .event_listener::<EventResponseReceived>()
            .await
            .unwrap();

        subject.wait_build_success().await.unwrap();
        page.goto(subject.url("/file.html").await.unwrap())
            .await
            .unwrap();
        let response = &responses.next().await.unwrap().response;
        assert_eq!(response.status, 200);
        assert_eq!(response.mime_type, "text/html");
        let title = page.get_title().await.unwrap().unwrap();
        assert_eq!(title, "I'm a page");
        page.goto(subject.url("/file.txt").await.unwrap())
            .await
            .unwrap();
        let response = &responses.next().await.unwrap().response;
        assert_eq!(response.status, 200);
        assert_eq!(response.mime_type, "text/plain");
        let content = page.content().await.unwrap();
        assert!(content.contains("I am text"));
    }

    #[tokio::test]
    async fn ignore_hidden_files() {
        let fixture = fixture().await.unwrap();
        fixture.write_file(".gitignore", "/out").await.unwrap();

        fixture
            .write_file(
                "src/.file.html",
                HtmlPage::default().title("can't find me").to_string(),
            )
            .await
            .unwrap();

        let build_command = Script::copying("src", "out")
            .into_executable()
            .await
            .unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        let browser = subject.connect_to_browser().await.unwrap();
        let page = browser.new_page("about:blank").await.unwrap();

        let mut responses = page
            .event_listener::<EventResponseReceived>()
            .await
            .unwrap();

        page.goto(subject.url("/.file.html").await.unwrap())
            .await
            .unwrap();

        let response = &responses.next().await.unwrap().response;
        assert_eq!(response.status, 404);
    }

    #[tokio::test]
    async fn forbid_symlinks() {
        let fixture = fixture().await.unwrap();
        fixture.write_file(".gitignore", "/out").await.unwrap();

        fixture
            .write_file(
                "src/real.html",
                HtmlPage::default().title("real page").to_string(),
            )
            .await
            .unwrap();

        symlink("real.html", fixture.root().join("src/symlink.html")).unwrap();
        let build_command = Script::copying("src", "out")
            .into_executable()
            .await
            .unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        let browser = subject.connect_to_browser().await.unwrap();
        let page = browser.new_page("about:blank").await.unwrap();

        let mut responses = page
            .event_listener::<EventResponseReceived>()
            .await
            .unwrap();

        subject.wait_build_success().await.unwrap();

        page.goto(subject.url("/symlink.html").await.unwrap())
            .await
            .unwrap();

        let response = &responses.next().await.unwrap().response;
        assert_eq!(response.status, 403);
    }

    #[tokio::test]
    async fn sigint() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        subject
            .wait_stderr("handling SIGINT & SIGTERM")
            .await
            .unwrap();
        subject.kill(Signal::INT).unwrap();
        let status = subject
            .wait_stderr_and_exit("received SIGINT")
            .await
            .unwrap();
        assert_eq!(status.code(), Some(0));
    }

    #[tokio::test]
    async fn sigterm() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        subject
            .wait_stderr("handling SIGINT & SIGTERM")
            .await
            .unwrap();
        subject.kill(Signal::TERM).unwrap();
        let status = subject
            .wait_stderr_and_exit("received SIGTERM")
            .await
            .unwrap();
        assert_eq!(status.code(), Some(0));
    }

    #[cfg(not(target_os = "macos"))]
    #[tokio::test]
    async fn cannot_find_browser_executable() {
        let mut fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        fixture.remove_browser();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        let status = subject
            .wait_stderr_and_exit("Error: launch browser")
            .await
            .unwrap();
        assert_eq!(status.code(), Some(1));
    }

    #[tokio::test]
    async fn not_inside_a_git_work_tree() {
        let fixture = fixture().await.unwrap();
        fs::remove_dir_all(fixture.root().join(".git"))
            .await
            .unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", "unused"])
            .await
            .unwrap();
        let status = subject
            .wait_stderr_and_exit("Error: find git repo")
            .await
            .unwrap();
        assert_eq!(status.code(), Some(1));
    }

    #[tokio::test]
    async fn build_command_not_found() {
        let fixture = fixture().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", "/dev/null/nope"])
            .await
            .unwrap();
        let status = subject
            .wait_stderr_and_exit("Error: spawn build")
            .await
            .unwrap();
        assert_eq!(status.code(), Some(1));
    }

    #[tokio::test]
    async fn subsequent_build_failed_to_spawn() {
        let fixture = fixture().await.unwrap();
        let build_command = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        fs::set_permissions(&build_command, Permissions::from_mode(0o644))
            .await
            .unwrap();
        fixture.write_file("trigger", "").await.unwrap();
        let status = subject
            .wait_stderr_and_exit("Error: build spawn")
            .await
            .unwrap();
        assert_eq!(status.code(), Some(1));
    }

    #[tokio::test]
    async fn subsequent_build_terminated_with_failure() {
        let fixture = fixture().await.unwrap();
        let build_command = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        fs::write(&build_command, Script::nu("exit 1"))
            .await
            .unwrap();
        fixture.write_file("trigger", "").await.unwrap();
        subject.wait_stderr("exit with 1").await.unwrap();
        fixture.write_file("trigger", "").await.unwrap();
        subject.wait_stderr("exit with 1").await.unwrap();
    }

    #[tokio::test]
    async fn build_process_restart() {
        let fixture = fixture().await.unwrap();
        fixture.write_file(".gitignore", "/out").await.unwrap();
        let build_command = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();

        fs::write(
            &build_command,
            Script::nu(indoc! {"
                loop {
                    print -e 'looping'
                    sleep 20sec
                }
            "}),
        )
        .await
        .unwrap();

        fixture.write_file("trigger", "").await.unwrap();
        subject.wait_stderr("build: stderr: looping").await.unwrap();
        fs::write(&build_command, Script::nu("print -e hello"))
            .await
            .unwrap();
        fixture.write_file("trigger-again", "").await.unwrap();
        subject.wait_stderr("build: SIGTERM ").await.unwrap();
        subject.wait_stderr(" exit without code").await.unwrap();
        subject.wait_stderr("build: stderr: hello").await.unwrap();
    }

    #[tokio::test]
    async fn build_command_not_executable() {
        let fixture = fixture().await.unwrap();
        let build_command = Script::noop().into_executable().await.unwrap();
        fs::set_permissions(&build_command, Permissions::from_mode(0o644))
            .await
            .unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &build_command])
            .await
            .unwrap();
        let status = subject
            .wait_stderr_and_exit("Error: spawn build")
            .await
            .unwrap();
        assert_eq!(status.code(), Some(1));
    }

    #[tokio::test]
    async fn initial_build_fail() {
        let fixture = fixture().await.unwrap();
        let build_command = Script::nu("exit 1").into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &build_command])
            .await
            .unwrap();
        subject.wait_stderr("exit with 1").await.unwrap();
    }

    #[tokio::test]
    async fn build_command_stderr() {
        let fixture = fixture().await.unwrap();
        let build_command = Script::nu("print -e '👋🏼'").into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &build_command])
            .await
            .unwrap();
        subject.wait_stderr("build: stderr: 👋🏼").await.unwrap();
    }

    #[tokio::test]
    async fn build_command_stdout() {
        let fixture = fixture().await.unwrap();
        let build_command = Script::nu("print '👋🏼'").into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &build_command])
            .await
            .unwrap();
        subject.wait_stderr("build: stdout: 👋🏼").await.unwrap();
    }

    #[tokio::test]
    async fn build_failure_followed_by_success() {
        let fixture = fixture().await.unwrap();
        let build_command = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        fs::write(&build_command, Script::nu("exit 1"))
            .await
            .unwrap();
        fixture.write_file("trigger", "").await.unwrap();
        subject.wait_stderr(" exit with 1").await.unwrap();
        fs::write(&build_command, Script::nu("exit 0"))
            .await
            .unwrap();
        fixture.write_file("trigger", "").await.unwrap();
        subject.wait_build_success().await.unwrap();
        subject.wait_browser_reload().await.unwrap();
    }

    #[tokio::test]
    async fn browser_window_not_at_default_chromiumoxide_dimensions() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        let browser = subject.connect_to_browser().await.unwrap();
        let page = browser.new_page("about:blank").await.unwrap();

        let window_id = browser
            .execute(
                GetWindowForTargetParams::builder()
                    .target_id(page.target_id().clone())
                    .build(),
            )
            .await
            .unwrap()
            .result
            .window_id;

        let window_bounds = browser
            .execute(GetWindowBoundsParams::new(window_id))
            .await
            .unwrap()
            .result
            .bounds;

        assert!(window_bounds.width.unwrap() > 800);
        assert!(window_bounds.height.unwrap() > 600);
    }

    #[tokio::test]
    async fn build_not_executed_on_git_ignored_file_create() {
        let fixture = fixture().await.unwrap();
        fixture
            .write_file(".gitignore", "/out\n/foo")
            .await
            .unwrap();
        let build_command = Script::nu("mkdir out").into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();

        fs::write(&build_command, Script::nu("touch out/foo-indicator"))
            .await
            .unwrap();

        fixture.write_file("foo", "no trigger").await.unwrap();
        subject
            .wait_stderr("all event paths are git ignored")
            .await
            .unwrap();

        fs::write(&build_command, Script::nu("touch out/bar-indicator"))
            .await
            .unwrap();

        fixture.write_file("bar", "trigger").await.unwrap();
        subject.wait_stderr("/bar").await.unwrap();
        subject.wait_build_success().await.unwrap();
        assert!(
            !fs::try_exists(fixture.root().join("out").join("foo-indicator"))
                .await
                .unwrap()
        );
        assert!(
            fs::try_exists(fixture.root().join("out").join("bar-indicator"))
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn build_not_executed_on_git_ignored_file_modify() {
        let fixture = fixture().await.unwrap();
        fixture
            .write_file(".gitignore", "/out\n/foo")
            .await
            .unwrap();
        fixture.write_file("foo", "create").await.unwrap();
        let build_command = Script::nu("mkdir out").into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();

        fs::write(&build_command, Script::nu("touch out/foo-indicator"))
            .await
            .unwrap();

        fixture.write_file("foo", "no trigger").await.unwrap();
        subject
            .wait_stderr("all event paths are git ignored")
            .await
            .unwrap();

        fs::write(&build_command, Script::nu("touch out/bar-indicator"))
            .await
            .unwrap();

        fixture.write_file("bar", "trigger").await.unwrap();
        subject.wait_stderr("/bar").await.unwrap();
        subject.wait_build_success().await.unwrap();
        assert!(
            !fs::try_exists(fixture.root().join("out").join("foo-indicator"))
                .await
                .unwrap()
        );
        assert!(
            fs::try_exists(fixture.root().join("out").join("bar-indicator"))
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn build_not_executed_on_git_ignored_file_remove() {
        let fixture = fixture().await.unwrap();
        fixture
            .write_file(".gitignore", "/out\n/foo")
            .await
            .unwrap();
        fixture.write_file("foo", "create").await.unwrap();
        let build_command = Script::nu("mkdir out").into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();

        fs::write(&build_command, Script::nu("touch out/foo-indicator"))
            .await
            .unwrap();

        fs::remove_file(fixture.root().join("foo")).await.unwrap();
        subject
            .wait_stderr("all event paths are git ignored")
            .await
            .unwrap();

        fs::write(&build_command, Script::nu("touch out/bar-indicator"))
            .await
            .unwrap();

        fixture.write_file("bar", "trigger").await.unwrap();
        subject.wait_stderr("/bar").await.unwrap();
        subject.wait_build_success().await.unwrap();
        assert!(
            !fs::try_exists(fixture.root().join("out").join("foo-indicator"))
                .await
                .unwrap()
        );
        assert!(
            fs::try_exists(fixture.root().join("out").join("bar-indicator"))
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn build_on_file_creation() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        fixture.write_file("new_file", "").await.unwrap();
        subject.wait_stderr("build: spawned ").await.unwrap();
    }

    #[tokio::test]
    async fn build_on_file_change() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        fixture.write_file("file", "").await.unwrap();
        subject.wait_stderr("build: spawned ").await.unwrap();
        fixture.write_file("file", "").await.unwrap();
        subject.wait_stderr("build: spawned ").await.unwrap();
    }

    #[tokio::test]
    async fn build_on_file_removal() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        fixture.write_file("file", "").await.unwrap();
        subject.wait_stderr("build: spawned ").await.unwrap();
        fs::remove_file(fixture.root().join("file")).await.unwrap();
        subject.wait_stderr("build: spawned ").await.unwrap();
    }

    #[tokio::test]
    async fn browser_reloads_following_build() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        subject.wait_browser_spawned().await.unwrap();
        subject.wait_build_success().await.unwrap();
        fixture.write_file("trigger", "").await.unwrap();
        subject.wait_browser_reload().await.unwrap();
    }

    #[tokio::test]
    async fn serve_dir_exists_after_termination() {
        let fixture = fixture().await.unwrap();

        fixture.write_file(".gitignore", "/out").await.unwrap();

        let build_command = Script::nu("mkdir out").into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        subject.kill(Signal::TERM).unwrap();
        subject.wait().await.unwrap();
        assert!(std::fs::exists(fixture.root().join("out")).unwrap())
    }

    #[tokio::test]
    async fn cdp_errors_are_reported() {
        let fixture = fixture().await.unwrap();
        let noop = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &noop])
            .await
            .unwrap();
        subject.wait_browser_spawned().await.unwrap();
        let browser = subject.connect_to_browser().await.unwrap();

        let browser_pid = browser
            .execute(GetProcessInfoParams {})
            .await
            .unwrap()
            .process_info
            .first()
            .unwrap()
            .id;

        kill_process(Pid::from_raw(browser_pid as i32).unwrap(), Signal::TERM).unwrap();
        subject.wait_stderr("WS Connection error:").await.unwrap();
    }

    #[tokio::test]
    async fn build_succeeds_while_being_terminated() {
        let fixture = fixture().await.unwrap();
        let build_command = Script::noop().into_executable().await.unwrap();
        let mut subject = fixture
            .spawn_subject(["unused", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();

        fs::write(
            &build_command,
            Script::bash(formatdoc! {r#"
                trap "exit 0" TERM
                echo "trap is set"
                while true; do
                    read -r _
                done
            "#}),
        )
        .await
        .unwrap();

        fixture.write_file("first trigger", "").await.unwrap();
        subject.wait_stderr("build: spawned ").await.unwrap();
        subject
            .wait_stderr("build: stdout: trap is set")
            .await
            .unwrap();
        fs::write(&build_command, Script::nu("")).await.unwrap();
        fixture.write_file("second trigger", "").await.unwrap();
        subject.wait_stderr("build: SIGTERM").await.unwrap();
        subject.wait_build_success().await.unwrap();
        subject.wait_stderr("build: spawned ").await.unwrap();
    }

    #[tokio::test]
    async fn symlink_serve_path() {
        let fixture = fixture().await.unwrap();

        fixture
            .write_file(
                "src/index.html",
                HtmlPage::default().title("some title").to_string(),
            )
            .await
            .unwrap();

        fixture.write_file(".gitignore", "/out").await.unwrap();

        let build_command = Script::nu(format!("{LN_EXE} -s src out"))
            .into_executable()
            .await
            .unwrap();

        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();
        subject.wait_build_success().await.unwrap();
        let browser = subject.connect_to_browser().await.unwrap();
        let page = browser
            .new_page(subject.url("/").await.unwrap())
            .await
            .unwrap();
        let title = page.get_title().await.unwrap().unwrap();
        assert_eq!(title, "some title");
    }

    #[tokio::test]
    async fn serve_path_resolved_at_request_time() {
        let fixture = fixture().await.unwrap();
        fixture.write_file(".gitignore", "/out").await.unwrap();

        fixture
            .write_file(
                "a/index.html",
                HtmlPage::default().title("first title").to_string(),
            )
            .await
            .unwrap();

        let build_command = Script::nu(format!("{LN_EXE} -s a out"))
            .into_executable()
            .await
            .unwrap();

        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command])
            .await
            .unwrap();

        subject.wait_build_success().await.unwrap();
        let browser = subject.connect_to_browser().await.unwrap();
        let page = browser
            .new_page(subject.url("/").await.unwrap())
            .await
            .unwrap();
        let title = page.get_title().await.unwrap().unwrap();
        assert_eq!(title, "first title");

        fs::write(
            &build_command,
            Script::nu(format!("{UNLINK_EXE} out; {LN_EXE} -s b out")),
        )
        .await
        .unwrap();

        fixture
            .write_file(
                "b/index.html",
                HtmlPage::default().title("second title").to_string(),
            )
            .await
            .unwrap();

        subject.wait_stderr("/b").await.unwrap();
        subject.wait_build_success().await.unwrap();
        page.reload().await.unwrap();
        let title = page.get_title().await.unwrap().unwrap();
        assert_eq!(title, "second title");
    }

    #[tokio::test]
    async fn build_command_arg_is_invocation_with_arguments() {
        let fixture = fixture().await.unwrap();
        fixture.write_file(".gitignore", "/out").await.unwrap();

        let build_command = Script::nu(indoc! {"
            def main (content: string) {
                $content | save --force out/file.txt
            }
        "})
        .into_executable()
        .await
        .unwrap();

        let mut subject = fixture
            .spawn_subject(["out", "--", &build_command, "555"])
            .await
            .unwrap();

        subject.wait_build_success().await.unwrap();
        let browser = subject.connect_to_browser().await.unwrap();

        let page = browser
            .new_page(subject.url("/file.txt").await.unwrap())
            .await
            .unwrap();

        page.wait_for_navigation().await.unwrap();
        let content = page.content().await.unwrap();
        assert!(content.contains("555"));
    }
}
