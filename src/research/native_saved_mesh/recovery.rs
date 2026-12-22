#[cfg(feature = "unstable-research")]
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
    /// Use [`Self::SharedBoundary`] and retry a disconnected all-planar carrier
    /// when its authored edges corroborate the corner.
    SharedBoundaryWithPlanarCorner,
}

#[cfg(feature = "unstable-research")]
thread_local! {
    static RECOVERY: Cell<Option<SavedMeshRecovery>> = const { Cell::new(None) };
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

#[cfg(feature = "unstable-research")]
pub(crate) fn planar_corner_enabled() -> bool {
    if let Some(recovery) = RECOVERY.get() {
        return recovery == SavedMeshRecovery::SharedBoundaryWithPlanarCorner;
    }
    std::env::var_os("RVT_RESEARCH_PLANAR_CORNER").is_some_and(|value| value == "1")
}

/// `RVT_RESEARCH_RENDERED_ASSETS=1`: the switch Measure sets to turn the
/// rendered-content pass on in an export
/// (`SavedMeshFidelity::rendered_content`), as it
/// can set no field of `ExportOptions`. Read only with `unstable-research`.
pub(crate) fn rendered_assets_requested() -> bool {
    #[cfg(feature = "unstable-research")]
    return std::env::var_os("RVT_RESEARCH_RENDERED_ASSETS").is_some_and(|value| value == "1");
    #[cfg(not(feature = "unstable-research"))]
    false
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
