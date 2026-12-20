//! Read-site registry for Client 2..N presentation isolation, built from the `cs1` census.
//! Encodes the three field sets and the verified `.text` hot sites; fails closed if any site is unmapped.
use x4::image;

/// The three canonical-player field sets identified by the `cs1` presentation census.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum FieldSet {
    /// Set 1: Parent, Vector, and Position fields (dominant hot-path reads).
    Set1ParentVectorPosition = 1,
    /// Set 2: Target and HUD anchor fields.
    Set2TargetHudAnchor = 2,
    /// Set 3: Camera and player room fields.
    Set3CameraPlayerRoom = 3,
}

/// Specific presentation identity field read by an X4 site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum SiteKind {
    /// Reads the canonical player's parent/controlled-ship link (Set 1).
    Parent = 0,
    /// Reads the canonical player's forward/motion vector (Set 1).
    Vector = 1,
    /// Reads the canonical player's world or zone position (Set 1).
    Position = 2,
    /// Reads the canonical player's selected target (Set 2).
    Target = 3,
    /// Reads the canonical player's HUD anchor component (Set 2).
    HudAnchor = 4,
    /// Reads the canonical player's camera binding (Set 3).
    Camera = 5,
    /// Reads the canonical player's room/cockpit container (Set 3).
    PlayerRoom = 6,
}

impl SiteKind {
    /// Return the `cs1` field set owning this read kind.
    pub(crate) const fn field_set(self) -> FieldSet {
        match self {
            Self::Parent | Self::Vector | Self::Position => FieldSet::Set1ParentVectorPosition,
            Self::Target | Self::HudAnchor => FieldSet::Set2TargetHudAnchor,
            Self::Camera | Self::PlayerRoom => FieldSet::Set3CameraPlayerRoom,
        }
    }
}

/// Backing storage region for a watched `pilot_present/census.h` field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum FieldBase {
    /// Offset from the canonical player object (`slot 1`'s `pslot_p1`).
    Player = 0,
    /// RVA from X4 9.00's image base (`pnat_base`).
    ImageGlobal = 1,
}

/// Player object offset for `PRES_PARENT` (Component parent link).
pub(crate) const PRES_PARENT: u32 = 0x70;
/// Player object offset for `PRES_VECTOR` (controlled-object vector: begin, end, capacity).
pub(crate) const PRES_VECTOR: u32 = 0x308;
/// Player object offset for `PRES_POSITION` (control position).
pub(crate) const PRES_POSITION: u32 = 0x6ab8;
/// Player object offset for `PRES_TARGET` (soft target).
pub(crate) const PRES_TARGET: u32 = 0x6dd0;
/// Player object offset for the Set 2 HUD / player anchor state word.
pub(crate) const PRES_HUD_ANCHOR: u32 = 0x6aa8;
/// Player object offset for the Set 3 player room / cockpit state word.
pub(crate) const PRES_PLAYER_ROOM: u32 = 0x6c00;
/// Total distinct X4 read sites catalogued across the `cs1` presentation census.
pub(crate) const CENSUS_SITE_TOTAL: usize = 40;

/// Descriptor for one of the 12 watched `pilot_present/census.h` fields across Sets 1..3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CensusField {
    /// Which census field set (`1..=3`) owns this watched field.
    pub(crate) set: FieldSet,
    /// Slot index (`0..4`) within the set, matching hardware DR0..DR3 order.
    pub(crate) index: u8,
    /// Whether `offset` is relative to the player object or X4's image base.
    pub(crate) base: FieldBase,
    /// Player struct byte offset or X4 9.00 image-global RVA.
    pub(crate) offset: u32,
    /// Swapped byte width of the field (`4`, `8`, or `24` bytes).
    pub(crate) width: u8,
    /// Short diagnostic label for this field.
    pub(crate) label: &'static str,
}

/// Exact Set 1 / Set 2 / Set 3 watched field table matching `pilot_present/census.h` (`sets[3][4]`).
pub(crate) const CENSUS_SETS: [[CensusField; 4]; 3] = [
    [
        CensusField {
            set: FieldSet::Set1ParentVectorPosition,
            index: 0,
            base: FieldBase::Player,
            offset: PRES_PARENT,
            width: 8,
            label: "pres_parent",
        },
        CensusField {
            set: FieldSet::Set1ParentVectorPosition,
            index: 1,
            base: FieldBase::Player,
            offset: PRES_VECTOR,
            width: 24,
            label: "pres_vector",
        },
        CensusField {
            set: FieldSet::Set1ParentVectorPosition,
            index: 2,
            base: FieldBase::Player,
            offset: PRES_POSITION,
            width: 4,
            label: "pres_position",
        },
        CensusField {
            set: FieldSet::Set1ParentVectorPosition,
            index: 3,
            base: FieldBase::ImageGlobal,
            offset: 0x6b661e8, // x4_build_table: not an RVA
            width: 8,
            label: "env_zone",
        },
    ],
    [
        CensusField {
            set: FieldSet::Set2TargetHudAnchor,
            index: 0,
            base: FieldBase::Player,
            offset: PRES_TARGET,
            width: 8,
            label: "pres_target",
        },
        CensusField {
            set: FieldSet::Set2TargetHudAnchor,
            index: 1,
            base: FieldBase::Player,
            offset: PRES_HUD_ANCHOR,
            width: 8,
            label: "hud_anchor",
        },
        CensusField {
            set: FieldSet::Set2TargetHudAnchor,
            index: 2,
            base: FieldBase::ImageGlobal,
            offset: 0x2f4b750, // x4_build_table: not an RVA
            width: 8,
            label: "input_rotation",
        },
        CensusField {
            set: FieldSet::Set2TargetHudAnchor,
            index: 3,
            base: FieldBase::ImageGlobal,
            offset: 0x31be630, // x4_build_table: not an RVA
            width: 8,
            label: "coefficients",
        },
    ],
    [
        CensusField {
            set: FieldSet::Set3CameraPlayerRoom,
            index: 0,
            base: FieldBase::ImageGlobal,
            offset: 0x38f0728, // x4_build_table: not an RVA
            width: 8,
            label: "triggers",
        },
        CensusField {
            set: FieldSet::Set3CameraPlayerRoom,
            index: 1,
            base: FieldBase::ImageGlobal,
            offset: 0x2f4b7d0, // x4_build_table: not an RVA
            width: 8,
            label: "input_full_stop",
        },
        CensusField {
            set: FieldSet::Set3CameraPlayerRoom,
            index: 2,
            base: FieldBase::ImageGlobal,
            offset: 0x2f4b828, // x4_build_table: not an RVA
            width: 8,
            label: "input_flight_control",
        },
        CensusField {
            set: FieldSet::Set3CameraPlayerRoom,
            index: 3,
            base: FieldBase::Player,
            offset: PRES_PLAYER_ROOM,
            width: 8,
            label: "player_room",
        },
    ],
];

/// Metadata for one of the three `cs1` presentation field sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FieldSetSpec {
    /// Census field-set identifier.
    pub(crate) set: FieldSet,
    /// Short diagnostic label for status rows.
    pub(crate) label: &'static str,
    /// Starting logical field index in the `PresContext` snapshot table.
    pub(crate) first_field: u16,
    /// Number of logical fields belonging to this set.
    pub(crate) field_count: u16,
}

/// The three `cs1` field sets served from an immutable per-client `PresContext`.
pub(crate) const FIELD_SETS: [FieldSetSpec; 3] = [
    FieldSetSpec {
        set: FieldSet::Set1ParentVectorPosition,
        label: "set1_parent_vec_pos",
        first_field: 0,
        field_count: 4,
    },
    FieldSetSpec {
        set: FieldSet::Set2TargetHudAnchor,
        label: "set2_target_hud",
        first_field: 4,
        field_count: 4,
    },
    FieldSetSpec {
        set: FieldSet::Set3CameraPlayerRoom,
        label: "set3_cam_room",
        first_field: 8,
        field_count: 4,
    },
];

/// Descriptor for one verified `.text` hot read site from the `cs1` census.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReadSite {
    /// Diagnostic name of the site.
    pub(crate) name: &'static str,
    /// Field read by this instruction site.
    pub(crate) kind: SiteKind,
    /// Logical index in the `PresContext` field table (`0..7`).
    pub(crate) field_index: u16,
    /// X4 9.00 `.text` RVA (relocated on later builds through the build table).
    pub(crate) rva_900: u32,
}

/// Top verified `.text` hot read sites from the `cs1` census (~50% of total presentation hits).
pub(crate) const HOT_SITES: [ReadSite; 2] = [
    ReadSite { name: "cs1_hot_parent_pos", kind: SiteKind::Position, field_index: 2, rva_900: 0x7d4a92 },
    ReadSite { name: "cs1_hot_vec_pos", kind: SiteKind::Vector, field_index: 1, rva_900: 0x7d4c2f },
];

/// Number of verified hot sites tracked by this registry.
pub(crate) const fn site_count() -> usize {
    HOT_SITES.len()
}

/// Total watched census fields across Sets 1, 2, and 3 (`3 * 4 = 12`).
pub(crate) const fn census_field_count() -> usize {
    CENSUS_SETS.len() * CENSUS_SETS[0].len()
}

/// Look up one `CensusField` descriptor by `(set, index)` (`index < 4`).
pub(crate) const fn census_field(set: FieldSet, index: usize) -> Option<&'static CensusField> {
    if index >= 4 {
        return None;
    }
    let set_idx = match set {
        FieldSet::Set1ParentVectorPosition => 0,
        FieldSet::Set2TargetHudAnchor => 1,
        FieldSet::Set3CameraPlayerRoom => 2,
    };
    Some(&CENSUS_SETS[set_idx][index])
}

/// Find a watched `CensusField` by its `(base, offset)` pair across all 3 census sets.
pub(crate) fn find_census_field(base: FieldBase, offset: u32) -> Option<&'static CensusField> {
    for group in &CENSUS_SETS {
        for field in group {
            if field.base == base && field.offset == offset {
                return Some(field);
            }
        }
    }
    None
}

/// Return the first site not accepted by `mapped`, or `None` when every site is mapped.
pub(crate) fn first_unmapped_with(mapped: impl Fn(u32) -> bool) -> Option<&'static ReadSite> {
    HOT_SITES.iter().find(|site| !mapped(site.rva_900))
}

/// Return `true` only when every hot site passes the supplied build-map predicate.
pub(crate) fn all_sites_mapped_with(mapped: impl Fn(u32) -> bool) -> bool {
    first_unmapped_with(mapped).is_none()
}

/// Fail-closed check: `true` only when every hot `.text` RVA is mapped on the running X4 build.
pub(crate) fn all_sites_mapped() -> bool {
    all_sites_mapped_with(image::mapped)
}
