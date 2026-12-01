use nix::{
    sys::signal::{Signal::SIGTERM, kill},
    unistd::Pid,
};

#[derive(Debug, derive_more::Deref, derive_more::DerefMut)]
pub struct DroppyChild(std::process::Child);

impl DroppyChild {
    pub fn new(child: std::process::Child) -> Self {
        Self(child)
    }
}

impl Drop for DroppyChild {
    fn drop(&mut self) {
        let _ = kill(Pid::from_raw(self.id() as i32), SIGTERM);
        let _ = self.0.wait();
    }
}
