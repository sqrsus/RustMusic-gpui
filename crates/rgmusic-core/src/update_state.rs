//! Update dialog state machine (ported from `store/updateDialog.ts`).

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdatePhase {
    #[default]
    Idle,
    Available,
    Downloading,
    Ready,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateOffer {
    pub can_install: bool,
    pub asset_name: String,
    pub asset_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateAction {
    None,
    Cancel,
    Install,
}

#[derive(Debug, Default)]
pub struct UpdateDialog {
    pub phase: UpdatePhase,
    pub offer: Option<UpdateOffer>,
    generation: u64,
    download_generation: Option<u64>,
    pub actions: Vec<UpdateAction>,
}

impl UpdateDialog {
    pub fn new() -> Self {
        Self {
            phase: UpdatePhase::Idle,
            ..Default::default()
        }
    }

    pub fn show(&mut self, offer: UpdateOffer) {
        self.offer = Some(offer);
        self.phase = UpdatePhase::Available;
    }

    /// Begin a download.  Returns the generation token.
    pub fn confirm(&mut self) -> u64 {
        self.generation += 1;
        self.download_generation = Some(self.generation);
        self.phase = UpdatePhase::Downloading;
        self.generation
    }

    pub fn cancel(&mut self) {
        self.generation += 1;
        self.download_generation = None;
        self.actions.push(UpdateAction::Cancel);
        self.phase = UpdatePhase::Available;
    }

    pub fn close(&mut self) {
        self.cancel();
    }

    /// A download finished.  Only the current generation may hand over to the
    /// installer; stale completions are ignored.
    pub fn complete_download(&mut self, generation: u64) -> UpdateAction {
        if self.download_generation != Some(generation) || self.generation != generation {
            return UpdateAction::None;
        }
        self.phase = UpdatePhase::Ready;
        self.actions.push(UpdateAction::Install);
        UpdateAction::Install
    }
}
