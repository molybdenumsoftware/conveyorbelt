use rustix::process::{Pid, Signal, kill_process};

#[derive(Debug, derive_more::Deref, derive_more::DerefMut)]
pub struct DroppyChild(std::process::Child);

impl DroppyChild {
    pub fn new(child: std::process::Child) -> Self {
        Self(child)
    }
}

impl Drop for DroppyChild {
    fn drop(&mut self) {
        let _ = kill_process(Pid::from_child(&self.0), Signal::TERM);
        let _ = self.0.wait();
    }
}
