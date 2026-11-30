use std::cell::Cell;

/// Selects the recovery behavior for one Saved mesh attachment request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SavedMeshRecovery {
    /// Use standard tessellation with the experimental recovery disabled.
    Standard,
    /// Try the experimental trim and shared-edge recovery on eligible faces.
    SharedBoundary,
}

thread_local! {
    static RECOVERY: Cell<Option<SavedMeshRecovery>> = const { Cell::new(None) };
}

pub(super) fn overrides_environment() -> Option<bool> {
    RECOVERY.get().map(|recovery| match recovery {
        SavedMeshRecovery::Standard => false,
        SavedMeshRecovery::SharedBoundary => true,
    })
}

pub(crate) fn with_recovery<T>(mode: Option<SavedMeshRecovery>, mesh: impl FnOnce() -> T) -> T {
    // The mesher can return early or unwind. Restore the caller's policy in
    // either case, including when a scope temporarily uses the environment.
    struct Restore<'a> {
        slot: &'a Cell<Option<SavedMeshRecovery>>,
        previous: Option<SavedMeshRecovery>,
    }

    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            self.slot.set(self.previous);
        }
    }

    RECOVERY.with(|slot| {
        let _restore = Restore {
            slot,
            previous: slot.replace(mode),
        };
        mesh()
    })
}
