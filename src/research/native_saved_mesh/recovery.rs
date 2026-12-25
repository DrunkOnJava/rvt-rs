use std::cell::Cell;

/// Selects the recovery behavior for one Saved mesh attachment request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SavedMeshRecovery {
    /// Use standard tessellation with the experimental recovery disabled.
    Standard,
    /// Try the experimental trim and shared-edge recovery on eligible faces.
    SharedBoundary,
    /// Use [`Self::SharedBoundary`] and plan matching oblique plane–cylinder
    /// edges when the saved samples agree.
    SharedBoundaryWithAgreeingStrip,
    /// The same as [`Self::SharedBoundary`]: a disconnected all-planar carrier
    /// whose edges record its corner is closed with every policy (RE-579).
    SharedBoundaryWithPlanarCorner,
}

#[cfg(feature = "unstable-research")]
thread_local! {
    static RECOVERY: Cell<Option<SavedMeshRecovery>> = const { Cell::new(None) };
}

// bim-ootb patch 0005: whether the mesh being decoded on this thread took a step the default
// reader does not take (a Hermite face, a loosely joined trim loop, a strip left out, an area
// check passed only at the wider limit). One element is decoded at a time on a thread.
thread_local! {
    static NEEDED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn note_needed() {
    NEEDED.set(true);
}

pub(crate) fn take_needed() -> bool {
    NEEDED.replace(false)
}

pub(crate) fn switch_enabled(read_environment: impl FnOnce() -> bool) -> bool {
    #[cfg(feature = "unstable-research")]
    if let Some(recovery) = RECOVERY.get() {
        return matches!(
            recovery,
            SavedMeshRecovery::SharedBoundary
                | SavedMeshRecovery::SharedBoundaryWithAgreeingStrip
                | SavedMeshRecovery::SharedBoundaryWithPlanarCorner
        );
    }
    read_environment()
}

pub(crate) fn agreeing_strip_enabled() -> bool {
    #[cfg(feature = "unstable-research")]
    {
        if let Some(recovery) = RECOVERY.get() {
            return recovery == SavedMeshRecovery::SharedBoundaryWithAgreeingStrip;
        }
        std::env::var_os("RVT_AGREEING_STRIP_PLAN").is_some_and(|value| value == "1")
    }
    #[cfg(not(feature = "unstable-research"))]
    false
}

/// Whether a disconnected all-planar carrier is closed at the corner its edges
/// record ([`super::planar_corner`], RE-579): always, but in a research build
/// with no policy set, where `RVT_RESEARCH_PLANAR_CORNER=0` gives a measurement
/// the bodies without it.
pub(crate) fn planar_corner_enabled() -> bool {
    #[cfg(feature = "unstable-research")]
    return RECOVERY.get().is_some()
        || std::env::var_os("RVT_RESEARCH_PLANAR_CORNER").is_none_or(|value| value != "0");
    #[cfg(not(feature = "unstable-research"))]
    true
}

/// Whether trees, shrubs and people are drawn from their display mesh (RE-628):
/// always, but in a research build, where `RVT_RESEARCH_RENDERED_ASSETS=0` gives
/// a measurement the bodies without it.
pub(crate) fn rendered_assets_enabled() -> bool {
    #[cfg(feature = "unstable-research")]
    return std::env::var_os("RVT_RESEARCH_RENDERED_ASSETS").is_none_or(|value| value != "0");
    #[cfg(not(feature = "unstable-research"))]
    true
}

#[cfg(not(feature = "unstable-research"))]
pub(crate) fn with_recovery<T>(_mode: Option<SavedMeshRecovery>, mesh: impl FnOnce() -> T) -> T {
    mesh()
}

#[cfg(feature = "unstable-research")]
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
