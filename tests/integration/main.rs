//! Every tests/*.rs file as a module of one test binary (C6): 77 binaries
//! took 118 s of build time where this one takes 13 s. A file's tests are
//! named `<file>::<test>`; tools/ci/verify-real-files.sh fails when a file
//! has no line here.

// Each file declares its own `mod common;`, so tests/common is compiled once
// per file that uses it, as when every file was its own binary.
#![allow(clippy::duplicate_mod)]

#[path = "../addin_references.rs"]
mod addin_references;
#[path = "../arc_wall_corpus.rs"]
mod arc_wall_corpus;
#[path = "../assemblies.rs"]
mod assemblies;
#[path = "../beam_ends.rs"]
mod beam_ends;
#[path = "../beam_levels_before_2024.rs"]
mod beam_levels_before_2024;
#[path = "../binary_inventory.rs"]
mod binary_inventory;
#[path = "../category_type_phase.rs"]
mod category_type_phase;
#[path = "../cfb_roundtrip_delta.rs"]
mod cfb_roundtrip_delta;
#[path = "../cli_ergonomics.rs"]
mod cli_ergonomics;
#[path = "../cli_real_files.rs"]
mod cli_real_files;
#[path = "../column_cut_body.rs"]
mod column_cut_body;
#[path = "../column_node_z.rs"]
mod column_node_z;
#[path = "../common_reference.rs"]
mod common_reference;
#[path = "../corpus_tier2_health.rs"]
mod corpus_tier2_health;
#[path = "../covering_finish.rs"]
mod covering_finish;
#[path = "../curtain_part_materials.rs"]
mod curtain_part_materials;
#[path = "../curtain_wall_doors.rs"]
mod curtain_wall_doors;
#[path = "../curtain_wall_openings.rs"]
mod curtain_wall_openings;
#[path = "../curtain_walls.rs"]
mod curtain_walls;
#[path = "../cut_short_files.rs"]
mod cut_short_files;
#[path = "../design_options.rs"]
mod design_options;
#[path = "../door_operations.rs"]
mod door_operations;
#[path = "../door_overall_sizes.rs"]
mod door_overall_sizes;
#[path = "../door_type_global_ids.rs"]
mod door_type_global_ids;
#[path = "../door_window_base_quantities.rs"]
mod door_window_base_quantities;
#[path = "../duct_and_pipe_ports.rs"]
mod duct_and_pipe_ports;
#[path = "../duct_fields.rs"]
mod duct_fields;
#[path = "../duct_names.rs"]
mod duct_names;
#[path = "../duct_segment_shape.rs"]
mod duct_segment_shape;
#[path = "../duct_segment_type_common.rs"]
mod duct_segment_type_common;
#[path = "../elem_table_corpus.rs"]
mod elem_table_corpus;
#[path = "../elem_table_frame.rs"]
mod elem_table_frame;
#[path = "../element_materials.rs"]
mod element_materials;
#[path = "../element_meshes.rs"]
mod element_meshes;
#[path = "../element_names.rs"]
mod element_names;
#[path = "../element_parameters.rs"]
mod element_parameters;
#[path = "../element_provenance_offsets.rs"]
mod element_provenance_offsets;
#[path = "../element_record_stages.rs"]
mod element_record_stages;
#[path = "../element_records_2025.rs"]
mod element_records_2025;
#[path = "../elements_that_draw.rs"]
mod elements_that_draw;
#[path = "../export_decisions_counts.rs"]
mod export_decisions_counts;
#[path = "../export_parameters_before_2023.rs"]
mod export_parameters_before_2023;
#[path = "../family_2014_extrusions.rs"]
mod family_2014_extrusions;
#[path = "../family_blends.rs"]
mod family_blends;
#[path = "../family_instance_ports.rs"]
mod family_instance_ports;
#[path = "../family_types.rs"]
mod family_types;
#[path = "../field_type_coverage.rs"]
mod field_type_coverage;
#[path = "../fitting_nominal_diameter.rs"]
mod fitting_nominal_diameter;
#[path = "../fuzz_regressions.rs"]
mod fuzz_regressions;
#[path = "../gltf_opening_cuts.rs"]
mod gltf_opening_cuts;
#[path = "../grids.rs"]
mod grids;
#[path = "../history_hardening.rs"]
mod history_hardening;
#[path = "../ifc_export_overrides.rs"]
mod ifc_export_overrides;
#[path = "../ifc_roundtrip.rs"]
mod ifc_roundtrip;
#[path = "../ifc_synthetic_project.rs"]
mod ifc_synthetic_project;
#[path = "../ifc_synthetic_structural.rs"]
mod ifc_synthetic_structural;
#[path = "../instance_types_before_2024.rs"]
mod instance_types_before_2024;
#[path = "../invert_elevation.rs"]
mod invert_elevation;
#[path = "../is_external.rs"]
mod is_external;
#[path = "../iter_elements_typed.rs"]
mod iter_elements_typed;
#[path = "../json_schema_contracts.rs"]
mod json_schema_contracts;
#[path = "../landing_soffits.rs"]
mod landing_soffits;
#[path = "../layered_corners.rs"]
mod layered_corners;
#[path = "../level_names.rs"]
mod level_names;
#[path = "../level_parameters.rs"]
mod level_parameters;
#[path = "../level_shared_elevation.rs"]
mod level_shared_elevation;
#[path = "../linked_ifc_merge.rs"]
mod linked_ifc_merge;
#[path = "../mep_connections.rs"]
mod mep_connections;
#[path = "../mep_elements.rs"]
mod mep_elements;
#[path = "../mep_systems.rs"]
mod mep_systems;
#[path = "../model_groups.rs"]
mod model_groups;
#[path = "../names_from_id_lists.rs"]
mod names_from_id_lists;
#[path = "../names_in_the_files_language.rs"]
mod names_in_the_files_language;
#[path = "../native_current_records.rs"]
mod native_current_records;
#[path = "../native_linked_models.rs"]
mod native_linked_models;
#[path = "../native_partitions_walk.rs"]
mod native_partitions_walk;
#[path = "../native_phases.rs"]
mod native_phases;
#[path = "../nested_parts.rs"]
mod nested_parts;
#[path = "../notched_stairs.rs"]
mod notched_stairs;
#[path = "../old_add_in_data.rs"]
mod old_add_in_data;
#[path = "../old_save_revit_class.rs"]
mod old_save_revit_class;
#[path = "../old_wall_types.rs"]
mod old_wall_types;
#[path = "../older_area_is_external.rs"]
mod older_area_is_external;
#[path = "../older_walls.rs"]
mod older_walls;
#[path = "../one_member_partitions.rs"]
mod one_member_partitions;
#[path = "../open_difat_chain.rs"]
mod open_difat_chain;
#[path = "../opening_cut_limits.rs"]
mod opening_cut_limits;
#[path = "../opening_placement_axes_before_2024.rs"]
mod opening_placement_axes_before_2024;
#[path = "../opening_solids.rs"]
mod opening_solids;
#[path = "../parameter_diagnostics.rs"]
mod parameter_diagnostics;
#[path = "../partition_record_chain.rs"]
mod partition_record_chain;
#[path = "../partition_scanner.rs"]
mod partition_scanner;
#[path = "../phase_filter.rs"]
mod phase_filter;
#[path = "../pipe_constraints.rs"]
mod pipe_constraints;
#[path = "../port_nesting.rs"]
mod port_nesting;
#[path = "../pre2011_native_records.rs"]
mod pre2011_native_records;
#[path = "../pre2015_native_records.rs"]
mod pre2015_native_records;
#[path = "../project_corpus_smoke.rs"]
mod project_corpus_smoke;
#[path = "../project_count_fixtures.rs"]
mod project_count_fixtures;
#[path = "../proxy_ports.rs"]
mod proxy_ports;
#[path = "../railing_bodies.rs"]
mod railing_bodies;
#[path = "../railing_height_before_2024.rs"]
mod railing_height_before_2024;
#[path = "../railing_type.rs"]
mod railing_type;
#[path = "../re15_geometry_invariants.rs"]
mod re15_geometry_invariants;
#[path = "../re19_door_window_wall_negative.rs"]
mod re19_door_window_wall_negative;
#[path = "../reference_values.rs"]
mod reference_values;
#[path = "../reinforcing_bars.rs"]
mod reinforcing_bars;
#[path = "../reproducible_outputs.rs"]
mod reproducible_outputs;
#[path = "../resource_limits_cli.rs"]
mod resource_limits_cli;
#[path = "../revit_global_ids.rs"]
mod revit_global_ids;
#[path = "../revit_property_sets.rs"]
mod revit_property_sets;
#[path = "../room_height_before_2024.rs"]
mod room_height_before_2024;
#[path = "../room_net_volume_before_2024.rs"]
mod room_net_volume_before_2024;
#[path = "../rooms_by_their_solid.rs"]
mod rooms_by_their_solid;
#[path = "../rooms_floors_from_records_only.rs"]
mod rooms_floors_from_records_only;
#[path = "../rvt_dump_cli.rs"]
mod rvt_dump_cli;
#[path = "../rvt_gltf_progress_cli.rs"]
mod rvt_gltf_progress_cli;
#[path = "../rvt_ifc_diagnostics_cli.rs"]
mod rvt_ifc_diagnostics_cli;
#[path = "../rvt_info_cli.rs"]
mod rvt_info_cli;
#[path = "../rvt_inspect_cli.rs"]
mod rvt_inspect_cli;
#[path = "../rvt_schedule_cli.rs"]
mod rvt_schedule_cli;
#[path = "../samples.rs"]
mod samples;
#[path = "../saved_hermite_recovery.rs"]
mod saved_hermite_recovery;
#[path = "../saved_mesh_face_regions.rs"]
mod saved_mesh_face_regions;
#[path = "../saved_mesh_limits.rs"]
mod saved_mesh_limits;
#[path = "../saved_schedules.rs"]
mod saved_schedules;
#[path = "../saved_shared_plane_boundary.rs"]
mod saved_shared_plane_boundary;
#[path = "../schema_bbox_marker.rs"]
mod schema_bbox_marker;
#[path = "../schema_registry_catalogs.rs"]
mod schema_registry_catalogs;
#[path = "../segment_length.rs"]
mod segment_length;
#[path = "../serial_number.rs"]
mod serial_number;
#[path = "../site_footprints.rs"]
mod site_footprints;
#[path = "../site_location.rs"]
mod site_location;
#[path = "../site_objects.rs"]
mod site_objects;
#[path = "../space_common.rs"]
mod space_common;
#[path = "../space_containment.rs"]
mod space_containment;
#[path = "../space_types.rs"]
mod space_types;
#[path = "../spatial_property_sets.rs"]
mod spatial_property_sets;
#[path = "../stairs_before_2024.rs"]
mod stairs_before_2024;
#[path = "../steel_sections.rs"]
mod steel_sections;
#[path = "../stored_storey_ids.rs"]
mod stored_storey_ids;
#[path = "../storeys_at_one_elevation.rs"]
mod storeys_at_one_elevation;
#[path = "../storeys_without_a_level.rs"]
mod storeys_without_a_level;
#[path = "../stream_layout.rs"]
mod stream_layout;
#[path = "../support_matrix.rs"]
mod support_matrix;
#[path = "../symbol_graphics.rs"]
mod symbol_graphics;
#[path = "../tagless_segments.rs"]
mod tagless_segments;
#[path = "../tapered_walls_2025.rs"]
mod tapered_walls_2025;
#[path = "../type_global_ids.rs"]
mod type_global_ids;
#[path = "../type_materials_from_records.rs"]
mod type_materials_from_records;
#[path = "../typed_no_geometry_types.rs"]
mod typed_no_geometry_types;
#[path = "../unfilled_openings.rs"]
mod unfilled_openings;
#[path = "../value_sources_offsets.rs"]
mod value_sources_offsets;
#[path = "../viewports_against_api.rs"]
mod viewports_against_api;
#[path = "../views.rs"]
mod views;
#[path = "../walker_to_ifc_integration.rs"]
mod walker_to_ifc_integration;
#[path = "../wall_axis.rs"]
mod wall_axis;
#[path = "../wall_columns.rs"]
mod wall_columns;
#[path = "../wall_ends.rs"]
mod wall_ends;
#[path = "../wall_in_wall_opening.rs"]
mod wall_in_wall_opening;
#[path = "../wall_parameters_2019.rs"]
mod wall_parameters_2019;
#[path = "../wall_profile_openings.rs"]
mod wall_profile_openings;

#[path = "../witness_registry.rs"]
mod witness_registry;
#[path = "../witness_verdict.rs"]
mod witness_verdict;
#[path = "../workbook.rs"]
mod workbook;
