use std::{collections::HashMap, f32::consts::FRAC_PI_2};

use bevy::{
    ecs::system::SystemParam,
    pbr::NotShadowCaster,
    prelude::*,
    render::mesh::Indices,
    ui::ComputedNode,
};

use crate::{
    environment::{pallets, BARREL_SPOTS},
    hud::HudState,
    shaders::{env_stylized_pbr_mat, PainterlyMaterial},
};

/// Total optimized size of the curated high-poly Drive GLBs copied into `assets/models/env/`.
pub const CURATED_ENV_PAYLOAD_MB: f32 = 13.3;
pub const ULTRA_ENV_PAYLOAD_MB: f32 = 15.1;

/// Marks original low-poly procedural obstacle/prop meshes hidden when High-Poly mode is active.
#[derive(Component)]
pub struct LowPolyEnvAsset;

/// Marks high-poly GLB `SceneRoot` entities sourced from the Google Drive CC0 3D asset library.
#[derive(Component, Clone, Copy)]
pub struct HighPolyEnvAsset {
    /// If true, only shown in `Ultra` tier (e.g., 95K-tri un-decimated Poly Haven pipe walls).
    pub ultra_only: bool,
    /// If true, disables shadow casting on spawned child meshes (huge WebGL2 shadow-cascade win
    /// for overhead/perimeter dressing that doesn't need crisp floor shadows).
    pub no_shadow_cast: bool,
}

/// Stored on each spawned child mesh of a `HighPolyEnvAsset` so we can switch between
/// Stylized Satin PBR and Raw glTF PBR instantaneously with zero allocations.
#[derive(Component)]
pub struct HighPolyMeshMaterials {
    pub raw: Handle<StandardMaterial>,
    pub stylized: Handle<PainterlyMaterial>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolyTier {
    /// Hero obstacles + barrels + pallets + crane + catwalks + key props (~260K env tris).
    Curated,
    /// Everything in Curated + 2x 95K-tri Poly Haven pipe walls + dense racks (~480K env tris).
    Ultra,
    /// Original procedural primitives (~6K env tris + 76K character).
    Original,
}

impl PolyTier {
    pub fn next(self) -> Self {
        match self {
            PolyTier::Curated => PolyTier::Ultra,
            PolyTier::Ultra => PolyTier::Original,
            PolyTier::Original => PolyTier::Curated,
        }
    }

    pub fn is_highpoly(self) -> bool {
        self != PolyTier::Original
    }
}

/// Live state & performance telemetry for the High-Poly 3D Prototype comparison widget.
#[derive(Resource)]
pub struct HighPolyProtoState {
    pub tier: PolyTier,
    pub stylized_shading: bool,
    pub applied_tier: PolyTier,
    pub applied_shading: bool,
    pub smoothed_fps: f32,
    pub smoothed_ms: f32,
    pub active_total_tris: usize,
    pub active_env_tris: usize,
    pub loaded_highpoly_meshes: usize,
    pub total_highpoly_roots: usize,
    pub stats_timer: f32,
    /// Deduplicates stylized `PainterlyMaterial` handles across instanced GLB scenes.
    pub mat_cache: HashMap<AssetId<StandardMaterial>, Handle<PainterlyMaterial>>,
}

impl Default for HighPolyProtoState {
    fn default() -> Self {
        Self {
            tier: PolyTier::Curated,
            stylized_shading: true,
            applied_tier: PolyTier::Curated,
            applied_shading: true,
            smoothed_fps: 60.0,
            smoothed_ms: 16.6,
            active_total_tris: 0,
            active_env_tris: 0,
            loaded_highpoly_meshes: 0,
            total_highpoly_roots: 0,
            stats_timer: 0.0,
            mat_cache: HashMap::new(),
        }
    }
}

#[derive(Component)]
pub struct ProtoModeButton;

#[derive(Component)]
pub struct ProtoModeButtonText;

#[derive(Component)]
pub struct ProtoShadeButton;

#[derive(Component)]
pub struct ProtoShadeButtonText;

#[derive(Component)]
pub struct ProtoStatsText;

#[derive(Component)]
pub struct ProtoPanelRoot;

fn spawn_glb(
    commands: &mut Commands,
    asset_server: &AssetServer,
    rel_path: &str,
    transform: Transform,
    ultra_only: bool,
    no_shadow_cast: bool,
    count: &mut usize,
) {
    let scene: Handle<Scene> = asset_server.load(format!("{rel_path}#Scene0"));
    commands.spawn((
        SceneRoot(scene),
        transform,
        if ultra_only {
            Visibility::Hidden
        } else {
            Visibility::Visible
        },
        HighPolyEnvAsset {
            ultra_only,
            no_shadow_cast,
        },
    ));
    *count += 1;
}

/// Spawns curated, texture-optimized high-polygon CC0 3D models from the user's Google Drive
/// library, precisely aligned to Rapier's existing physics colliders plus architectural/street
/// warehouse dressing around the perimeter and overhead ceiling.
pub fn spawn_highpoly_environment(mut commands: Commands, asset_server: Res<AssetServer>) {
    let mut count = 0usize;

    // -------------------------------------------------------------------------
    // 1. Direct 1:1 Parkour Obstacle Replacements (aligned to physics.rs!)
    //    All hero obstacles cast shadows so the courtyard has grounded sunlit depth.
    // -------------------------------------------------------------------------

    // 1a. Right Shipping Container (collider: 4.4 x 1.5 x 4.4 at (6.0, 0.75, -3.5))
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/mint_open_shipping_container.glb",
        Transform::from_xyz(6.0, 0.75, -3.5)
            .with_rotation(Quat::from_rotation_y(-FRAC_PI_2))
            .with_scale(Vec3::new(4.4 / 1.90, 1.5 / 1.33, 4.4 / 1.85)),
        false,
        false,
        &mut count,
    );

    // 1b. Left Vault Crate (collider: 2.8 x 1.1 x 1.8 at (-5.5, 0.55, -2.0))
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/grab3d_skate_ledge_box.glb",
        Transform::from_xyz(-5.5, 0.0, -2.0)
            .with_scale(Vec3::new(2.8 / 3.00, 1.10 / 0.46, 1.8 / 0.60)),
        false,
        false,
        &mut count,
    );

    // 1c. Angled Launch Kicker Ramp (rises from z=-8.8 to z=-12.0, top y=1.02m, width 2.8m)
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/grab3d_skate_kicker_ramp.glb",
        Transform::from_xyz(-5.6, 0.0, -10.50)
            .with_scale(Vec3::new(2.8 / 1.20, 1.02 / 0.51, 3.45 / 1.55)),
        false,
        false,
        &mut count,
    );

    // 1d. Container Step-Up Concrete Block (collider: 2.2 x 0.72 x 1.1 at (6.0, 0.36, -6.25))
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/grab3d_skate_ledge_box.glb",
        Transform::from_xyz(6.0, 0.0, -6.25)
            .with_scale(Vec3::new(2.2 / 3.00, 0.72 / 0.46, 1.1 / 0.60)),
        false,
        false,
        &mut count,
    );

    // 1e. Low Steel Speed-Vault Rail (collider: 2.8 x 0.96 x 0.28 at (5.4, 0.48, 2.6))
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/grab3d_crowd_barrier_fence.glb",
        Transform::from_xyz(5.4, 0.0, 2.6)
            .with_scale(Vec3::new(2.8 / 2.32, 0.96 / 1.20, 0.44 / 0.66)),
        false,
        false,
        &mut count,
    );

    // 1f. Back Center Balance Ledge (collider: 7.0 x 0.70 x 1.4 at (0.0, 0.35, -13.0))
    for lx in [-1.75_f32, 1.75] {
        spawn_glb(
            &mut commands,
            &asset_server,
            "models/env/grab3d_skate_ledge_box.glb",
            Transform::from_xyz(lx, 0.0, -13.0)
                .with_scale(Vec3::new(3.5 / 3.00, 0.70 / 0.46, 1.4 / 0.60)),
            false,
            false,
            &mut count,
        );
    }

    // 1g. Industrial Barrels (BARREL_SPOTS: radius 0.30m, height 0.92m)
    for (idx, &(bx, bz, is_teal)) in BARREL_SPOTS.iter().enumerate() {
        if is_teal || idx % 2 == 0 {
            spawn_glb(
                &mut commands,
                &asset_server,
                "models/env/ph_industrial_metal_barrel.glb",
                Transform::from_xyz(bx, 0.0, bz)
                    .with_rotation(Quat::from_rotation_y(idx as f32 * 1.15))
                    .with_scale(Vec3::new(0.60 / 0.63, 0.92 / 0.93, 0.60 / 0.64)),
                false,
                false,
                &mut count,
            );
        } else {
            spawn_glb(
                &mut commands,
                &asset_server,
                "models/env/ph_alley_burn_barrel.glb",
                Transform::from_xyz(bx, 0.0, bz)
                    .with_rotation(Quat::from_rotation_y(idx as f32 * 0.85))
                    .with_scale(Vec3::new(0.60 / 0.59, 0.92 / 0.86, 0.60 / 0.59)),
                false,
                false,
                &mut count,
            );
        }
    }

    // 1h. Stacked Wooden Pallets (pallets(): 1.25 x 0.14 x 1.05, centered at y)
    // Non-shadow-caster saves ~115K tris x shadow cascades while staying grounded on the floor!
    for (x, y, z, yaw) in pallets() {
        spawn_glb(
            &mut commands,
            &asset_server,
            "models/env/mint_wooden_pallet.glb",
            Transform::from_xyz(x, y, z)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(1.25 / 1.91, 0.14 / 0.33, 1.05 / 1.68)),
            false,
            true,
            &mut count,
        );
    }

    // -------------------------------------------------------------------------
    // 2. High-Poly Architectural & Overhead Warehouse Dressing
    //    (perimeter & ceiling only — NotShadowCaster keeps WebGL2 smooth!)
    // -------------------------------------------------------------------------

    // 2a. Overhead Gantry Crane spanning the upper warehouse roof trusses (24K tris)
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/grab3d_overhead_crane.glb",
        Transform::from_xyz(0.0, 6.2, -9.5).with_scale(Vec3::new(1.80, 0.72, 1.10)),
        false,
        true,
        &mut count,
    );

    // 2b. Industrial Steel Catwalks along both upper side walls (3 key segments per side in Curated,
    //     full 5 per side in Ultra)
    for side in [-1.0_f32, 1.0] {
        for seg in 0..5 {
            let z = 1.6 - seg as f32 * 4.7;
            let ultra_only = seg == 0 || seg == 4;
            spawn_glb(
                &mut commands,
                &asset_server,
                "models/env/grab3d_industrial_catwalk.glb",
                Transform::from_xyz(side * 9.05, 5.15, z)
                    .with_rotation(Quat::from_rotation_y(if side < 0.0 {
                        0.0
                    } else {
                        std::f32::consts::PI
                    }))
                    .with_scale(Vec3::new(1.10, 0.56, 1.56)),
                ultra_only,
                true,
                &mut count,
            );
        }
    }

    // 2c. Roller Shutter Warehouse Loading Door on back graffiti wall (1.1K tris, ultra crisp!)
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/ph_rollershutter_door.glb",
        Transform::from_xyz(-1.55, 0.0, -20.52).with_scale(Vec3::new(1.55, 1.52, 1.15)),
        false,
        true,
        &mut count,
    );

    // 2d. ULTRA-ONLY Stress Test: 2x 94.8K-tri Poly Haven Industrial Pipework (190K tris!)
    for px in [-7.1_f32, 7.1] {
        spawn_glb(
            &mut commands,
            &asset_server,
            "models/env/ph_modular_industrial_pipes.glb",
            Transform::from_xyz(px, 1.6, -20.32).with_scale(Vec3::new(1.15, 1.45, 1.15)),
            true,
            true,
            &mut count,
        );
    }

    // 2e. Circular HVAC Airducts mounted high along side walls
    for &(ax, az, yaw, ultra_only) in &[
        (-9.7_f32, -13.0_f32, FRAC_PI_2, false),
        (9.7, -5.0, -FRAC_PI_2, true),
    ] {
        spawn_glb(
            &mut commands,
            &asset_server,
            "models/env/ph_modular_airduct_circular.glb",
            Transform::from_xyz(ax, 8.2, az)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(1.25, 1.25, 1.15)),
            ultra_only,
            true,
            &mut count,
        );
    }

    // 2f. Heavy-Duty Warehouse Pallet Racks tucked tight against far side walls
    for &(rx, yaw, ultra_only) in &[(-9.05_f32, FRAC_PI_2, false), (9.05, -FRAC_PI_2, true)] {
        spawn_glb(
            &mut commands,
            &asset_server,
            "models/env/mint_warehouse_pallet_rack.glb",
            Transform::from_xyz(rx, 1.65, -14.3)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(1.70)),
            ultra_only,
            true,
            &mut count,
        );
    }

    // 2g. Glowing Urban Neon Sign above back loading bay & Wall-Mounted CCTV Cameras
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/grab3d_neon_sign.glb",
        Transform::from_xyz(0.0, 3.88, -20.42).with_scale(Vec3::splat(2.15)),
        false,
        true,
        &mut count,
    );
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/ph_urban_security_camera.glb",
        Transform::from_xyz(-9.25, 4.35, -6.2)
            .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.85, 0.28, 0.0))
            .with_scale(Vec3::splat(1.55)),
        false,
        true,
        &mut count,
    );
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/ph_urban_security_camera.glb",
        Transform::from_xyz(9.25, 4.35, -10.8)
            .with_rotation(Quat::from_euler(EulerRot::YXZ, -0.95, 0.28, 0.0))
            .with_scale(Vec3::splat(1.55)),
        true,
        true,
        &mut count,
    );

    // -------------------------------------------------------------------------
    // 3. High-Detail Street-Culture & Warehouse Storytelling Props
    // -------------------------------------------------------------------------

    // Urban Alley Metal Dumpster in back-left perimeter
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/grab3d_urban_dumpster.glb",
        Transform::from_xyz(-5.3, 0.0, -19.3)
            .with_rotation(Quat::from_rotation_y(0.14))
            .with_scale(Vec3::new(1.25, 1.15, 1.25)),
        false,
        true,
        &mut count,
    );

    // Illuminated Drink Vending Machine tucked against right wall
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/grab3d_vending_machine_drinks.glb",
        Transform::from_xyz(9.30, 0.0, 0.1)
            .with_rotation(Quat::from_rotation_y(-FRAC_PI_2))
            .with_scale(Vec3::splat(1.10)),
        false,
        true,
        &mut count,
    );

    // Sticker-covered Urban Boombox perched on right edge of back balance ledge
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/ph_boombox_stickers_urban.glb",
        Transform::from_xyz(2.85, 0.70, -13.0)
            .with_rotation(Quat::from_rotation_y(-0.38))
            .with_scale(Vec3::splat(1.15)),
        false,
        true,
        &mut count,
    );

    // Graffiti Spray Paint Cans near back ledge & left graffiti wall
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/ph_spray_paint_cans_graffiti.glb",
        Transform::from_xyz(-2.90, 0.70, -13.05)
            .with_rotation(Quat::from_rotation_y(0.55))
            .with_scale(Vec3::splat(1.45)),
        false,
        true,
        &mut count,
    );
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/ph_spray_paint_cans_graffiti.glb",
        Transform::from_xyz(-9.45, 0.0, -2.4)
            .with_rotation(Quat::from_rotation_y(1.4))
            .with_scale(Vec3::splat(1.55)),
        true,
        true,
        &mut count,
    );

    // Industrial Hand Truck parked near back-right pallets
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/ph_warehouse_hand_truck.glb",
        Transform::from_xyz(7.2, 0.0, -17.8)
            .with_rotation(Quat::from_rotation_y(-2.1))
            .with_scale(Vec3::splat(1.12)),
        false,
        true,
        &mut count,
    );

    // Worn Cardboard Boxes near perimeter pallets & container back corner
    for &(bx, by, bz, yaw, s, ultra_only) in &[
        (7.9_f32, 0.25_f32, -15.3_f32, 0.25_f32, 1.45_f32, false),
        (-7.4, 0.25, -16.1, -0.40, 1.40, true),
        (7.55, 1.74, -4.95, 0.35, 1.35, false),
    ] {
        spawn_glb(
            &mut commands,
            &asset_server,
            "models/env/ph_warehouse_cardboard_box.glb",
            Transform::from_xyz(bx, by, bz)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(s)),
            ultra_only,
            true,
            &mut count,
        );
    }

    // Weathered Rubber Tyres leaning near back corners
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/ph_old_rubber_tyre.glb",
        Transform::from_xyz(-9.45, 0.37, -17.9)
            .with_rotation(Quat::from_euler(EulerRot::YXZ, 1.35, 0.22, 0.0))
            .with_scale(Vec3::splat(1.25)),
        false,
        true,
        &mut count,
    );
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/ph_old_rubber_tyre.glb",
        Transform::from_xyz(9.40, 0.37, -17.3)
            .with_rotation(Quat::from_euler(EulerRot::YXZ, -1.25, 0.22, 0.0))
            .with_scale(Vec3::splat(1.25)),
        false,
        true,
        &mut count,
    );

    // Sectioned Metal Ladder leaning against back-right brick pier (29K tris -> Ultra tier)
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/ph_sectioned_metal_ladder.glb",
        Transform::from_xyz(5.6, 0.0, -20.15)
            .with_rotation(Quat::from_rotation_x(-0.14))
            .with_scale(Vec3::new(1.30, 1.65, 1.30)),
        true,
        true,
        &mut count,
    );

    // Graphic Street Skateboard resting beside left vault crate
    spawn_glb(
        &mut commands,
        &asset_server,
        "models/env/grab3d_skateboard.glb",
        Transform::from_xyz(-3.85, 0.0, -1.65)
            .with_rotation(Quat::from_rotation_y(0.45))
            .with_scale(Vec3::splat(1.15)),
        false,
        true,
        &mut count,
    );

    commands.insert_resource(HighPolyProtoState {
        total_highpoly_roots: count,
        ..default()
    });
}

/// Spawns the compact interactive High-Poly vs. Original comparison & live FPS/triangle telemetry
/// widget tucked cleanly below the top-right Score pill.
pub fn spawn_highpoly_proto_hud(mut commands: Commands) {
    let glass = Color::srgba(0.05, 0.08, 0.12, 0.72);
    let accent_cyan = Color::srgb(0.32, 0.90, 0.98);
    let accent_ochre = Color::srgb(0.96, 0.72, 0.22);
    let cream = Color::srgb(0.95, 0.94, 0.90);

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                top: Val::Px(84.0),
                width: Val::Px(240.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
                border: UiRect::right(Val::Px(3.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            },
            BackgroundColor(glass),
            BorderColor(accent_cyan),
            BorderRadius::all(Val::Px(6.0)),
            ZIndex(22),
            ProtoPanelRoot,
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("HIGH-POLY 3D PROTOTYPE"),
                TextFont {
                    font_size: 10.5,
                    ..default()
                },
                TextColor(accent_ochre),
            ));

            // 3-Tier Mode toggle button ([P]: Curated -> Ultra -> Original)
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.10, 0.44, 0.56, 0.88)),
                    BorderColor(accent_cyan),
                    BorderRadius::all(Val::Px(4.0)),
                    ProtoModeButton,
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new("[P] TIER: CURATED HIGH-POLY"),
                        TextFont {
                            font_size: 10.8,
                            ..default()
                        },
                        TextColor(cream),
                        ProtoModeButtonText,
                    ));
                });

            // Shading toggle button ([B])
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.45, 0.32, 0.08, 0.85)),
                    BorderColor(accent_ochre),
                    BorderRadius::all(Val::Px(4.0)),
                    ProtoShadeButton,
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new("[B] SHADE: STYLIZED PBR"),
                        TextFont {
                            font_size: 10.5,
                            ..default()
                        },
                        TextColor(cream),
                        ProtoShadeButtonText,
                    ));
                });

            // Live FPS + triangle + payload telemetry readout
            panel.spawn((
                Text::new("FPS: -- | Loading Drive GLBs..."),
                TextFont {
                    font_size: 10.5,
                    ..default()
                },
                TextColor(Color::srgb(0.82, 0.88, 0.92)),
                ProtoStatsText,
            ));
        });
}

fn point_in_node(pos: Vec2, gtf: &GlobalTransform, computed: &ComputedNode) -> bool {
    let center = gtf.translation().truncate();
    let half = computed.size() * 0.5;
    (pos.x - center.x).abs() <= half.x && (pos.y - center.y).abs() <= half.y
}

fn mesh_triangle_count(mesh: &Mesh) -> usize {
    if let Some(indices) = mesh.indices() {
        match indices {
            Indices::U16(v) => v.len() / 3,
            Indices::U32(v) => v.len() / 3,
        }
    } else {
        mesh.count_vertices() / 3
    }
}

#[derive(SystemParam)]
pub struct ProtoSceneQueries<'w, 's> {
    pub parents: Query<'w, 's, &'static Parent>,
    pub highpoly_roots: Query<'w, 's, &'static HighPolyEnvAsset>,
    pub new_std_meshes: Query<
        'w,
        's,
        (Entity, &'static MeshMaterial3d<StandardMaterial>),
        (With<Mesh3d>, Without<HighPolyMeshMaterials>),
    >,
    pub upgraded_meshes: Query<'w, 's, (Entity, &'static HighPolyMeshMaterials)>,
    pub all_visible_meshes: Query<
        'w,
        's,
        (
            &'static Mesh3d,
            &'static InheritedVisibility,
            Option<&'static HighPolyMeshMaterials>,
        ),
    >,
    pub vis_high: Query<
        'w,
        's,
        (&'static HighPolyEnvAsset, &'static mut Visibility),
        Without<LowPolyEnvAsset>,
    >,
    pub vis_low: Query<'w, 's, &'static mut Visibility, (With<LowPolyEnvAsset>, Without<HighPolyEnvAsset>)>,
}

#[derive(SystemParam)]
pub struct ProtoUiQueries<'w, 's> {
    pub windows: Query<'w, 's, &'static Window>,
    pub panel: Query<'w, 's, (&'static GlobalTransform, &'static ComputedNode), With<ProtoPanelRoot>>,
    pub mode_btn: Query<
        'w,
        's,
        (
            &'static GlobalTransform,
            &'static ComputedNode,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
        (With<ProtoModeButton>, Without<ProtoShadeButton>),
    >,
    pub shade_btn: Query<
        'w,
        's,
        (
            &'static GlobalTransform,
            &'static ComputedNode,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
        (With<ProtoShadeButton>, Without<ProtoModeButton>),
    >,
    pub texts: ParamSet<
        'w,
        's,
        (
            Query<'w, 's, &'static mut Text, With<ProtoModeButtonText>>,
            Query<'w, 's, &'static mut Text, With<ProtoShadeButtonText>>,
            Query<'w, 's, &'static mut Text, With<ProtoStatsText>>,
        ),
    >,
}

/// Discovers newly spawned GLB child meshes under `HighPolyEnvAsset`, deduplicates & upgrades
/// their materials to stylized satin PBR, applies `NotShadowCaster` to decorative dressing,
/// handles `[P]` / `[B]` and click interactions, and updates live FPS + exact triangle counts.
#[allow(clippy::too_many_arguments)]
pub fn update_highpoly_proto_system(
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    mut state: ResMut<HighPolyProtoState>,
    mut hud_state: ResMut<HudState>,
    meshes_assets: Res<Assets<Mesh>>,
    std_materials: Res<Assets<StandardMaterial>>,
    mut painterly_materials: ResMut<Assets<PainterlyMaterial>>,
    mut scene_q: ProtoSceneQueries,
    mut ui_q: ProtoUiQueries,
) {
    // 1. Discover & upgrade newly loaded High-Poly Drive GLB child meshes
    for (entity, mat_handle) in &scene_q.new_std_meshes {
        let mut cur = entity;
        let mut root_cfg: Option<HighPolyEnvAsset> = scene_q.highpoly_roots.get(cur).ok().copied();
        while root_cfg.is_none() {
            if let Ok(p) = scene_q.parents.get(cur) {
                cur = p.get();
                if let Ok(cfg) = scene_q.highpoly_roots.get(cur) {
                    root_cfg = Some(*cfg);
                }
            } else {
                break;
            }
        }
        let Some(cfg) = root_cfg else {
            continue;
        };
        let raw_handle = mat_handle.0.clone();
        let stylized_handle = if let Some(cached) = state.mat_cache.get(&raw_handle.id()) {
            cached.clone()
        } else {
            let Some(std_mat) = std_materials.get(&raw_handle).cloned() else {
                continue;
            };
            let h = painterly_materials.add(env_stylized_pbr_mat(std_mat));
            state.mat_cache.insert(raw_handle.id(), h.clone());
            h
        };

        let mut ec = commands.entity(entity);
        ec.insert(HighPolyMeshMaterials {
            raw: raw_handle,
            stylized: stylized_handle.clone(),
        });
        if cfg.no_shadow_cast {
            ec.insert(NotShadowCaster);
        }
        if state.stylized_shading {
            ec.remove::<MeshMaterial3d<StandardMaterial>>()
                .insert(MeshMaterial3d(stylized_handle));
        }
        state.loaded_highpoly_meshes += 1;
    }

    // 2. Keyboard & pointer/touch input for the prototype toggle widget
    let cursor = ui_q.windows.get_single().ok().and_then(|w| w.cursor_position());
    let mut taps: Vec<Vec2> = Vec::new();
    if mouse.just_pressed(MouseButton::Left) {
        if let Some(p) = cursor {
            taps.push(p);
        }
    }
    for t in touches.iter_just_pressed() {
        taps.push(t.position());
    }

    let over_panel = cursor
        .map(|p| {
            ui_q.panel
                .get_single()
                .map(|(gtf, c)| point_in_node(p, gtf, c))
                .unwrap_or(false)
        })
        .unwrap_or(false);
    let tapped_panel = taps.iter().any(|&p| {
        ui_q.panel
            .get_single()
            .map(|(gtf, c)| point_in_node(p, gtf, c))
            .unwrap_or(false)
    });
    if over_panel || tapped_panel {
        hud_state.pointer_over_ui = true;
    }

    let mut toggle_mode = keys.just_pressed(KeyCode::KeyP);
    let mut toggle_shade = keys.just_pressed(KeyCode::KeyB);

    if let Ok((gtf, comp, _, _)) = ui_q.mode_btn.get_single() {
        if taps.iter().any(|&p| point_in_node(p, gtf, comp)) {
            toggle_mode = true;
        }
    }
    if let Ok((gtf, comp, _, _)) = ui_q.shade_btn.get_single() {
        if taps.iter().any(|&p| point_in_node(p, gtf, comp)) {
            toggle_shade = true;
        }
    }

    if toggle_mode {
        state.tier = state.tier.next();
    }
    if toggle_shade {
        state.stylized_shading = !state.stylized_shading;
    }

    // 3. Apply visibility swap when tier changes
    if state.tier != state.applied_tier {
        state.applied_tier = state.tier;
        for (cfg, mut v) in &mut scene_q.vis_high {
            *v = match state.tier {
                PolyTier::Original => Visibility::Hidden,
                PolyTier::Curated => {
                    if cfg.ultra_only {
                        Visibility::Hidden
                    } else {
                        Visibility::Visible
                    }
                }
                PolyTier::Ultra => Visibility::Visible,
            };
        }
        let lp_vis = if state.tier == PolyTier::Original {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        for mut v in &mut scene_q.vis_low {
            *v = lp_vis;
        }
    }

    // 4. Apply Stylized Satin PBR vs. Raw glTF PBR swap
    if state.stylized_shading != state.applied_shading {
        state.applied_shading = state.stylized_shading;
        for (entity, mats) in &scene_q.upgraded_meshes {
            if state.stylized_shading {
                commands
                    .entity(entity)
                    .remove::<MeshMaterial3d<StandardMaterial>>()
                    .insert(MeshMaterial3d(mats.stylized.clone()));
            } else {
                commands
                    .entity(entity)
                    .remove::<MeshMaterial3d<PainterlyMaterial>>()
                    .insert(MeshMaterial3d(mats.raw.clone()));
            }
        }
    }

    // 5. Update smoothed FPS & exact visible triangle counts (every 0.25s to keep HUD readable)
    let dt = time.delta_secs().clamp(0.001, 0.25);
    let inst_fps = 1.0 / dt;
    let inst_ms = dt * 1000.0;
    state.smoothed_fps = state.smoothed_fps * 0.90 + inst_fps * 0.10;
    state.smoothed_ms = state.smoothed_ms * 0.90 + inst_ms * 0.10;

    state.stats_timer += dt;
    if state.stats_timer >= 0.25 || toggle_mode || toggle_shade {
        state.stats_timer = 0.0;
        let mut total_tris = 0usize;
        let mut hp_env_tris = 0usize;
        for (mesh3d, vis, hp_opt) in &scene_q.all_visible_meshes {
            if !vis.get() {
                continue;
            }
            if let Some(mesh) = meshes_assets.get(&mesh3d.0) {
                let t = mesh_triangle_count(mesh);
                total_tris += t;
                if hp_opt.is_some() {
                    hp_env_tris += t;
                }
            }
        }
        state.active_total_tris = total_tris;
        state.active_env_tris = hp_env_tris;

        if let Ok((_, _, mut bg, mut border)) = ui_q.mode_btn.get_single_mut() {
            match state.tier {
                PolyTier::Curated => {
                    bg.0 = Color::srgba(0.10, 0.44, 0.56, 0.90);
                    border.0 = Color::srgb(0.32, 0.92, 1.0);
                }
                PolyTier::Ultra => {
                    bg.0 = Color::srgba(0.56, 0.16, 0.22, 0.90);
                    border.0 = Color::srgb(0.98, 0.42, 0.34);
                }
                PolyTier::Original => {
                    bg.0 = Color::srgba(0.48, 0.30, 0.10, 0.88);
                    border.0 = Color::srgb(0.96, 0.72, 0.22);
                }
            }
        }
        if let Ok((_, _, mut bg, mut border)) = ui_q.shade_btn.get_single_mut() {
            if !state.tier.is_highpoly() {
                bg.0 = Color::srgba(0.10, 0.12, 0.16, 0.45);
                border.0 = Color::srgba(0.45, 0.50, 0.55, 0.35);
            } else if state.stylized_shading {
                bg.0 = Color::srgba(0.45, 0.32, 0.08, 0.85);
                border.0 = Color::srgb(0.96, 0.72, 0.22);
            } else {
                bg.0 = Color::srgba(0.14, 0.18, 0.24, 0.85);
                border.0 = Color::srgba(0.68, 0.76, 0.84, 0.75);
            }
        }

        if let Ok(mut txt) = ui_q.texts.p0().get_single_mut() {
            **txt = match state.tier {
                PolyTier::Curated => "[P] TIER: CURATED HIGH-POLY".to_string(),
                PolyTier::Ultra => "[P] TIER: ULTRA (ALL DRIVE 3D)".to_string(),
                PolyTier::Original => "[P] TIER: ORIGINAL LOW-POLY".to_string(),
            };
        }
        if let Ok(mut txt) = ui_q.texts.p1().get_single_mut() {
            **txt = if !state.tier.is_highpoly() {
                "[B] SHADE: PAINTERLY TOON".to_string()
            } else if state.stylized_shading {
                "[B] SHADE: STYLIZED PBR".to_string()
            } else {
                "[B] SHADE: RAW GLTF PBR".to_string()
            };
        }
        if let Ok(mut txt) = ui_q.texts.p2().get_single_mut() {
            let tris_k = state.active_total_tris as f32 / 1000.0;
            let env_k = state.active_env_tris as f32 / 1000.0;
            match state.tier {
                PolyTier::Curated => {
                    **txt = format!(
                        "{:.0} FPS ({:.1} ms)\n{:.0}K tris ({:.0}K Drive 3D)\n{:.1} MB GLB | Hero Shadows",
                        state.smoothed_fps,
                        state.smoothed_ms,
                        tris_k,
                        env_k,
                        CURATED_ENV_PAYLOAD_MB,
                    );
                }
                PolyTier::Ultra => {
                    **txt = format!(
                        "{:.0} FPS ({:.1} ms)\n{:.0}K tris ({:.0}K Drive 3D)\n{:.1} MB GLB | +190K Pipes",
                        state.smoothed_fps,
                        state.smoothed_ms,
                        tris_k,
                        env_k,
                        ULTRA_ENV_PAYLOAD_MB,
                    );
                }
                PolyTier::Original => {
                    **txt = format!(
                        "{:.0} FPS ({:.1} ms)\n{:.0}K tris (200K char + prims)\n0.0 MB env GLBs",
                        state.smoothed_fps,
                        state.smoothed_ms,
                        tris_k,
                    );
                }
            }
        }
    }
}
