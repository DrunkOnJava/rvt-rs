//! Validate the generated shared-edge contract from the runnable research probe.
#[path = "../probes/examples/probe_plane_cylinder_shared_boundary.rs"]
mod probe;

#[test]
fn standalone_shared_boundary_review() -> anyhow::Result<()> {
    probe::verify_strict_modes()
}
