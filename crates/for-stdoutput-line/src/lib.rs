use std::io::BufRead as _;

use futures::future::BoxFuture;
use tokio::io::AsyncBufReadExt as _;

pub trait ForStdoutputLineStd {
    fn for_stderr_line(
        &mut self,
        f: impl FnMut(&str) + Send + 'static,
    ) -> std::thread::JoinHandle<()>;
    fn for_stdout_line(
        &mut self,
        f: impl FnMut(&str) + Send + 'static,
    ) -> std::thread::JoinHandle<()>;
}

impl ForStdoutputLineStd for std::process::Child {
    fn for_stderr_line(
        &mut self,
        mut f: impl FnMut(&str) + Send + 'static,
    ) -> std::thread::JoinHandle<()> {
        let child_stderr = self.stderr.take().expect("child has stderr handle");
        let mut child_stderr_lines = std::io::BufReader::new(child_stderr).lines();

        std::thread::spawn(move || {
            while let Some(Ok(line)) = child_stderr_lines.next() {
                f(&line);
            }
        })
    }

    fn for_stdout_line(
        &mut self,
        mut f: impl FnMut(&str) + Send + 'static,
    ) -> std::thread::JoinHandle<()> {
        let child_stdout = self.stdout.take().expect("child has stdout handle");
        let mut child_stdout_lines = std::io::BufReader::new(child_stdout).lines();

        std::thread::spawn(move || {
            while let Some(Ok(line)) = child_stdout_lines.next() {
                f(&line);
            }
        })
    }
}

pub trait ForStdoutputLine {
    type JoinHandle;
    type FnReturn;
    fn for_stderr_line(
        &mut self,
        f: impl (FnMut(&str) -> Self::FnReturn) + Send + 'static,
    ) -> Self::JoinHandle;
    fn for_stdout_line(
        &mut self,
        f: impl (FnMut(&str) -> Self::FnReturn) + Send + 'static,
    ) -> Self::JoinHandle;
}

impl ForStdoutputLine for tokio::process::Child {
    type JoinHandle = tokio::task::JoinHandle<()>;
    type FnReturn = BoxFuture<'static, ()>;
    fn for_stderr_line(
        &mut self,
        mut f: impl (FnMut(&str) -> Self::FnReturn) + Send + 'static,
    ) -> Self::JoinHandle {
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
        mut f: impl (FnMut(&str) -> Self::FnReturn) + Send + 'static,
    ) -> Self::JoinHandle {
        let child_stdout = self.stdout.take().expect("child has stdout handle");
        let mut stdout_lines = tokio::io::BufReader::new(child_stdout).lines();

        tokio::spawn(async move {
            while let Ok(Some(line)) = stdout_lines.next_line().await {
                f(&line).await;
            }
        })
    }
}
