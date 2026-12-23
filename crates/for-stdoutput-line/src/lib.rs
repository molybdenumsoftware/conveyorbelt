use futures::future::BoxFuture;
use tokio::io::AsyncBufReadExt as _;

pub trait ForStdoutputLine {
    fn for_stderr_line(
        &mut self,
        f: impl (FnMut(&str) -> BoxFuture<'static, ()>) + Send + 'static,
    ) -> tokio::task::JoinHandle<()>;
    fn for_stdout_line(
        &mut self,
        f: impl (FnMut(&str) -> BoxFuture<'static, ()>) + Send + 'static,
    ) -> tokio::task::JoinHandle<()>;
}

impl ForStdoutputLine for tokio::process::Child {
    fn for_stderr_line(
        &mut self,
        mut f: impl (FnMut(&str) -> BoxFuture<'static, ()>) + Send + 'static,
    ) -> tokio::task::JoinHandle<()> {
        let child_stderr = self.stderr.take().expect("child has stderr handle");
        let mut stderr_lines = tokio::io::BufReader::new(child_stderr).lines();

        tokio::spawn(async move {
            while let Ok(Some(line)) = stderr_lines.next_line().await {
                f(&line).await;
            }
        })
    }

    fn for_stdout_line(
        &mut self,
        mut f: impl (FnMut(&str) -> BoxFuture<'static, ()>) + Send + 'static,
    ) -> tokio::task::JoinHandle<()> {
        let child_stdout = self.stdout.take().expect("child has stdout handle");
        let mut stdout_lines = tokio::io::BufReader::new(child_stdout).lines();

        tokio::spawn(async move {
            while let Ok(Some(line)) = stdout_lines.next_line().await {
                f(&line).await;
            }
        })
    }
}
