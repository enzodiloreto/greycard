//! The left pane's lists' weights in sharing its height, kept between
//! runs by section name. The sharing itself is the pane's layout's
//! (`share-folders` in app.slint); this only reads the weights out for
//! the settings file and puts them back at the start.

use std::collections::BTreeMap;

use crate::App;

/// A sharing list, by the name the settings keep its weight under,
/// with the panel's property for it.
type Share = (&'static str, fn(&App) -> f32, fn(&App, f32));

const SHARES: &[Share] = &[
    ("folders", App::get_share_folders, App::set_share_folders),
    (
        "collections",
        App::get_share_collections,
        App::set_share_collections,
    ),
    ("presets", App::get_share_presets, App::set_share_presets),
    (
        "snapshots",
        App::get_share_snapshots,
        App::set_share_snapshots,
    ),
    ("history", App::get_share_history, App::set_share_history),
];

/// The weights the last run left; a list not named, or named with a
/// weight that is no number or not above nothing, weighs one.
pub(crate) fn show(app: &App, kept: &BTreeMap<String, f32>) {
    for (name, _, set) in SHARES {
        let w = kept
            .get(*name)
            .copied()
            .filter(|w| w.is_finite() && *w > 0.0)
            .unwrap_or(1.0);
        set(app, w);
    }
}

/// The weights now, by name: only those not one, so a file whose
/// lists were never dragged says nothing of them.
pub(crate) fn read(app: &App) -> BTreeMap<String, f32> {
    SHARES
        .iter()
        .map(|(name, get, _)| (name.to_string(), get(app)))
        .filter(|(_, w)| *w != 1.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use slint::{ComponentHandle, ModelRc, VecModel};

    use super::*;
    use crate::testing::{click, drag, settle, window};
    use crate::{CollectionChip, FolderRow, HistoryRow};

    /// The left sections a loupe pane stacks, by their element ids.
    const SECTIONS: [&str; 3] = ["folders-section", "snapshots-section", "history-section"];

    /// The one library order these tests use: under the glass tabs
    /// only one section builds at a time, so an order that moves a
    /// section has nothing to move it against.
    const LIBRARY_ORDER: [&str; 8] = [
        "roots",
        "folders",
        "collections",
        "queue",
        "metadata",
        "presets",
        "snapshots",
        "history",
    ];

    /// The left-stack tab that builds `id`'s section: the glass pane
    /// shows one block at a time (design/SPEC.md: the rail picks
    /// Navigator, Snapshots or History in Loupe, Roots, Collections,
    /// Queue or Metadata in Library).
    fn tab_of(app: &App, id: &str) -> &'static str {
        match id {
            "folders-section" if app.get_grid_open() => "roots",
            "folders-section" => "navigator",
            "snapshots-section" => "snapshots",
            "history-section" => "history",
            "collections-section" => "collections",
            "queue-section" => "queue",
            _ => "navigator",
        }
    }

    /// A pane with `rows` folders and `snapshots_count` snapshots, its
    /// history rows matched to the folders.
    fn pane(rows: usize, snapshots_count: usize) -> App {
        pane_folded(rows, snapshots_count, false)
    }

    /// [`pane`], with its snapshots folded or not.
    fn pane_folded(rows: usize, snapshots_count: usize, folded: bool) -> App {
        let app = window(3);
        app.set_collapsed_snapshots(folded);
        let folders: Vec<FolderRow> = (0..rows)
            .map(|i| FolderRow {
                name: format!("folder {i}").into(),
                path: format!("/nowhere/{i}").into(),
                count: 3,
                ..Default::default()
            })
            .collect();
        app.set_folder_tree(ModelRc::new(VecModel::from(folders)));
        app.set_folder_tree_shown(true);
        let snapshots: Vec<slint::SharedString> = (0..snapshots_count)
            .map(|i| format!("snapshot {i}").into())
            .collect();
        app.set_snapshot_names(ModelRc::new(VecModel::from(snapshots)));
        let history: Vec<HistoryRow> = (0..rows)
            .map(|i| HistoryRow {
                name: format!("step {i}").into(),
                ..Default::default()
            })
            .collect();
        app.set_history_rows(ModelRc::new(VecModel::from(history)));
        settle(&app);
        app
    }

    /// The window at 1500 wide and `height` tall, settled.
    fn sized(app: &App, height: f32) {
        app.window()
            .set_size(slint::LogicalSize::new(1500.0, height));
        settle(app);
        settle(app);
    }

    /// One wheel step of `dy` over the left pane.
    fn wheel(app: &App, dy: f32) {
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(100.0, 200.0),
                delta_x: 0.0,
                delta_y: dy,
            });
        settle(app);
    }

    /// `id`'s section in the left pane, its top and height: switch to
    /// its tab first (only that section is built), then wheel it into
    /// view and back up as the old stacked pane needed.
    fn section(app: &App, id: &str) -> (f32, f32) {
        app.set_left_stack_tab(tab_of(app, id).into());
        settle(app);
        let find = || {
            i_slint_backend_testing::ElementHandle::find_by_element_id(app, &format!("App::{id}"))
                .next()
                .map(|e| (e.absolute_position().y, e.size().height))
        };
        let mut found = find();
        let mut steps = 0;
        while found.is_none() && steps < 40 {
            wheel(app, -60.0);
            steps += 1;
            found = find();
        }
        if steps > 0 {
            wheel(app, 10_000.0);
        }
        found.unwrap_or_else(|| panic!("{id} in the left pane"))
    }

    /// The stacked sections' heights, measured one tab at a time:
    /// since the pane shows one block at a time these are not heights
    /// from one layout, and no assertion may treat them as shares of
    /// one pane.
    fn heights(app: &App) -> Vec<f32> {
        SECTIONS.iter().map(|id| section(app, id).1).collect()
    }

    /// `what` at `got` against `want`, within 2 px.
    fn near(got: f32, want: f32, what: &str) {
        assert!((got - want).abs() <= 2.0, "{what}: {got} against {want}");
    }

    /// A point in the 8 px over `id`'s top, where a share edge would
    /// sit between it and the block above.
    fn gap_above(app: &App, id: &str) -> (f32, f32) {
        (100.0, section(app, id).0 - 4.0)
    }

    /// The sections' heights at a short window: each at the floor it
    /// will not go under.
    fn floors(app: &App) -> Vec<f32> {
        sized(app, 500.0);
        let floors = heights(app);
        sized(app, 1600.0);
        floors
    }

    /// The pointer to the corner, `ms` of mock time, the timers run.
    fn after(app: &App, ms: u64) {
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(0.0, 0.0),
            });
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
        slint::platform::update_timers_and_animations();
    }

    /// Time passing with the pointer where it rests.
    fn tick(_app: &App) {
        for _ in 0..5 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
            slint::platform::update_timers_and_animations();
        }
    }

    /// Snapshots unfolded and watched as it glides open: its height
    /// every 10 ms, twelve times.
    fn opening(app: &App) -> Vec<f32> {
        app.set_collapsed_snapshots(false);
        after(app, 0);
        let mut steps = Vec::new();
        for _ in 0..12 {
            after(app, 10);
            steps.push(heights(app)[1]);
        }
        steps
    }

    /// An opening that has landed: its last step barely moves, and
    /// settled it stands where that step left it.
    fn lands_without_a_step(app: &App, steps: &[f32], said: &str) {
        let n = steps.len();
        assert!(
            (steps[n - 1] - steps[n - 2]).abs() < 10.0,
            "{said}: a step at the end, {steps:?}"
        );
        settle(app);
        settle(app);
        let landed = heights(app)[1];
        near(landed, steps[n - 1], said);
        assert!(
            (landed - steps[n - 1]).abs() <= 1.0,
            "{said}: landed at {landed}, its last step {}",
            steps[n - 1]
        );
    }

    /// Library's pane: `rows` collections beside the folders, the
    /// Library open on its roots tab.
    /// §924 (merge): upstream's gap-hand tests were written for its
    /// stacked pane, where FOLDERS/PRESETS/SNAPSHOTS stand together
    /// and a gap between neighbours can come alive. The glass pane
    /// (§873) builds one block at a time — FOLDERS on the navigator
    /// tab, SNAPSHOTS on its own — so the two sides of a gap never
    /// report together, and no gap ever shows the hand. These pin
    /// that, long lists and all, instead of the stacked pane's turn.
    #[test]
    fn a_gap_in_a_tabbed_pane_shows_no_hand() {
        let hover = |app: &App| {
            let (x, y) = gap_above(app, "snapshots-section");
            for dy in [0.0, 1.0] {
                app.window()
                    .dispatch_event(slint::platform::WindowEvent::PointerMoved {
                        position: slint::LogicalPosition::new(x, y + dy),
                    });
                slint::platform::update_timers_and_animations();
            }
        };
        for (folders, snapshots) in [(5, 5), (60, 60), (60, 5)] {
            let app = pane(folders, snapshots);
            sized(&app, 1600.0);
            hover(&app);
            assert!(
                !app.invoke_share_live(0, 3),
                "tabbed pane: the gap's neighbours never stand together \
                 (folders {folders}, snapshots {snapshots})"
            );
        }
    }

    /// §924 (merge): as above — a pointer resting in the gap above
    /// SNAPSHOTS, its list changing under it, never sees the hand
    /// turn, because FOLDERS (the gap's other side) is not built
    /// while the SNAPSHOTS tab stands.
    #[test]
    fn a_resting_pointer_sees_no_gap_turn_in_a_tabbed_pane() {
        let app = pane(60, 60);
        sized(&app, 1600.0);
        let snapshots = |n: usize| {
            let rows: Vec<slint::SharedString> =
                (0..n).map(|i| format!("snapshot {i}").into()).collect();
            app.set_snapshot_names(ModelRc::new(VecModel::from(rows)));
            tick(&app);
        };
        let (x, y) = gap_above(&app, "snapshots-section");
        let rest = |dy: f32| {
            app.window()
                .dispatch_event(slint::platform::WindowEvent::PointerMoved {
                    position: slint::LogicalPosition::new(x, y + dy),
                });
            tick(&app);
        };
        let still = |said: &str| {
            let (gx, gy) = gap_above(&app, "snapshots-section");
            near(gx, x, said);
            near(gy, y, said);
        };
        rest(0.0);
        assert!(
            !app.invoke_share_live(0, 3),
            "sixty snapshots, no hand in a tabbed pane"
        );
        snapshots(5);
        still("the gap stayed under the pointer");
        assert!(!app.invoke_share_live(0, 3), "not asked yet");
        rest(1.0);
        assert!(!app.invoke_share_live(0, 3), "a move asked: still no hand");
        snapshots(60);
        still("the gap stayed under the pointer");
        rest(0.0);
        assert!(!app.invoke_share_live(0, 3), "a move asked: no hand again");
    }

    /// The share edges lie over the padding at a box's foot, never over
    /// what the box holds nor the header below: a press low on TAKE
    /// takes a snapshot, one low on the last folder row picks that
    /// folder, and one on the title under an edge folds its section.
    /// Library's pane with FOLDERS and COLLECTIONS open, `rows` rows
    /// each, in `order`.
    fn library_pane(rows: usize, order: &[&str]) -> App {
        let app = pane(rows, 0);
        let collections: Vec<CollectionChip> = (0..rows)
            .map(|i| CollectionChip {
                id: format!("c{i}").into(),
                name: format!("collection {i}").into(),
                ..Default::default()
            })
            .collect();
        app.set_collections(ModelRc::new(VecModel::from(collections)));
        app.set_grid_open(true);
        app.set_left_order(ModelRc::new(VecModel::from(
            order
                .iter()
                .map(|s| slint::SharedString::from(*s))
                .collect::<Vec<_>>(),
        )));
        settle(&app);
        app.set_left_stack_tab("roots".into());
        settle(&app);
        sized(&app, 1600.0);
        app
    }

    #[test]
    fn weights_not_numbers_read_as_one() {
        let app = window(1);
        let kept: BTreeMap<String, f32> = [
            ("presets".to_string(), f32::NAN),
            ("history".to_string(), -2.0),
            ("folders".to_string(), 0.25),
        ]
        .into();
        show(&app, &kept);
        assert_eq!(app.get_share_presets(), 1.0);
        assert_eq!(app.get_share_history(), 1.0);
        assert_eq!(app.get_share_folders(), 0.25);
        // What was read back is what `show` writes: persisted shares
        // round-trip, anything else resting at the default.
        let kept = read(&app);
        let next = window(1);
        show(&next, &kept);
        assert_eq!(next.get_share_folders(), 0.25);
        assert_eq!(next.get_share_snapshots(), 1.0);
        assert_eq!(read(&next), kept);
    }

    /// A click in a snapshots header folds it, at its top edge and
    /// deeper, folded or grown, and writes no share.
    #[test]
    fn a_click_in_a_snapshots_header_folds_it() {
        for rows in [60usize, 5] {
            let app = pane(rows, rows);
            sized(&app, 1600.0);
            for dy in [1.0, 4.0, 7.0] {
                let top = section(&app, "snapshots-section").0;
                click(&app, 100.0, top + dy);
                settle(&app);
                assert!(
                    app.get_collapsed_snapshots(),
                    "folded by a click {dy} px into its header"
                );
                app.set_collapsed_snapshots(false);
                settle(&app);
                settle(&app);
            }
            assert!(read(&app).is_empty(), "a click folds without writing");
        }
    }

    /// A press at a section's foot is the section's own: at the
    /// folder line it picks the folder, at TAKE it takes, at the
    /// title it folds — each within 2 px of the foot, where the
    /// share edge over the block above used to sit.
    #[test]
    fn a_press_at_a_sections_foot_is_the_sections() {
        use i_slint_backend_testing::ElementHandle;
        use std::cell::Cell;
        use std::rc::Rc;

        let app = pane(3, 3);
        app.set_selected(0);
        sized(&app, 1600.0);
        let found = |id: &str, key: &str| {
            let e = crate::testing::keyed(&app, id, key)
                .unwrap_or_else(|| panic!("{key} in the left pane"));
            (e.absolute_position(), e.size())
        };

        // The folder line, on the navigator tab.
        app.set_left_stack_tab("navigator".into());
        settle(&app);
        let picked = Rc::new(Cell::new(-1i32));
        app.on_folder_tree_picked({
            let picked = picked.clone();
            move |i| picked.set(i)
        });
        let (at, size) = found("FoldersSection::folder-line", "/nowhere/2");
        for dy in [2.0, size.height / 2.0, size.height - 2.0] {
            picked.set(-1);
            click(&app, at.x + size.width / 2.0, at.y + dy);
            settle(&app);
            assert_eq!(
                picked.get(),
                2,
                "the folder picked {dy} px down its {size:?}"
            );
        }

        // TAKE, on the snapshots tab.
        app.set_left_stack_tab("snapshots".into());
        settle(&app);
        let taken = Rc::new(Cell::new(0i32));
        app.on_snapshot_taken({
            let taken = taken.clone();
            move || taken.set(taken.get() + 1)
        });
        let take = ElementHandle::find_by_element_id(&app, "SnapshotsSection::take-button")
            .next()
            .expect("TAKE in the left pane");
        let (at, size) = (take.absolute_position(), take.size());
        for dy in [2.0, size.height / 2.0, size.height - 2.0] {
            let before = taken.get();
            click(&app, at.x + size.width / 2.0, at.y + dy);
            settle(&app);
            assert_eq!(
                taken.get(),
                before + 1,
                "TAKE taken {dy} px down its {size:?}"
            );
        }

        // And the title folds, as a header does.
        let title = crate::testing::section_part(&app, "SnapshotsSection", "Section::title-words")
            .expect("SNAPSHOTS's words");
        let (at, size) = (title.absolute_position(), title.size());
        click(&app, at.x + size.width / 2.0, at.y + size.height / 2.0);
        settle(&app);
        assert!(
            app.get_collapsed_snapshots(),
            "SNAPSHOTS folded by its title"
        );
    }

    /// A press at a library list's foot is the list's own, on the
    /// roots tab for folders and on its own tab for collections.
    #[test]
    fn a_press_at_a_library_lists_foot_is_the_lists() {
        use std::cell::Cell;
        use std::rc::Rc;

        let app = library_pane(3, &LIBRARY_ORDER);
        let found = |id: &str, key: &str| {
            let e = crate::testing::keyed(&app, id, key)
                .unwrap_or_else(|| panic!("{key} in the left pane"));
            (e.absolute_position(), e.size())
        };

        let folder = Rc::new(Cell::new(-1i32));
        app.on_folder_tree_picked({
            let folder = folder.clone();
            move |i| folder.set(i)
        });
        let (at, size) = found("FoldersSection::folder-line", "/nowhere/2");
        for dy_from_foot in [2.0, 1.0] {
            folder.set(-1);
            click(
                &app,
                at.x + size.width / 2.0,
                at.y + size.height - dy_from_foot,
            );
            settle(&app);
            assert_eq!(
                folder.get(),
                2,
                "the folder picked {dy_from_foot} px up its foot"
            );
        }

        app.set_left_stack_tab("collections".into());
        settle(&app);
        let collection = Rc::new(Cell::new(String::new()));
        app.on_collection_picked({
            let collection = collection.clone();
            move |id| collection.set(id.to_string())
        });
        let (at, size) = found("CollectionsSection::collection-row", "c2");
        for dy_from_foot in [2.0, 1.0] {
            collection.set(String::new());
            click(
                &app,
                at.x + size.width / 2.0,
                at.y + size.height - dy_from_foot,
            );
            settle(&app);
            assert_eq!(
                collection.take(),
                "c2",
                "the collection picked {dy_from_foot} px up its foot"
            );
        }
    }

    /// Every y of the queue's header opens its view: the header is
    /// the pick, top to bottom, and opens without writing a share.
    #[test]
    fn every_y_of_the_queue_header_opens_its_view() {
        use i_slint_backend_testing::ElementHandle;
        use std::cell::Cell;
        use std::rc::Rc;

        let app = library_pane(60, &LIBRARY_ORDER);
        app.set_left_stack_tab("queue".into());
        settle(&app);
        let opened = Rc::new(Cell::new(0i32));
        app.on_queue_view_picked({
            let opened = opened.clone();
            move || opened.set(opened.get() + 1)
        });
        let e = ElementHandle::find_by_element_type_name(&app, "QueueHeader")
            .find(|e| e.size().height > 0.0)
            .expect("the queue's header in Library");
        let at = e.absolute_position();
        let size = e.size();
        assert!(
            size.height >= 30.0,
            "the queue's header stands {} px",
            size.height
        );
        let mut dy = 0.5;
        while dy < size.height {
            let before = opened.get();
            click(&app, at.x + size.width / 2.0, at.y + dy);
            settle(&app);
            assert_eq!(
                opened.get(),
                before + 1,
                "the queue opened by a press {dy} px down its header"
            );
            dy += 1.0;
        }
        assert!(read(&app).is_empty());
    }

    /// A grown list folds from the height it had, gliding through
    /// the heights between, to below its floor, and opens back.
    #[test]
    fn a_grown_list_folds_from_its_share_and_opens_back_to_it() {
        let app = pane(60, 60);
        // Read heights straight off the element while a fold glides:
        // `heights` settles first (the tab switch does), and a settle
        // carries the animation to its end.
        let snap_h = |app: &App| {
            i_slint_backend_testing::ElementHandle::find_by_element_id(
                app,
                "App::snapshots-section",
            )
            .next()
            .map(|e| e.size().height)
            .expect("snapshots built on its tab")
        };
        sized(&app, 1600.0);
        let floor = floors(&app);
        let open = heights(&app);
        assert!(
            open[1] > floor[1] + 60.0,
            "SNAPSHOTS grown: {open:?} {floor:?}"
        );

        app.set_left_stack_tab("snapshots".into());
        settle(&app);
        app.set_collapsed_snapshots(true);
        after(&app, 0);
        after(&app, 10);
        let mid = snap_h(&app);
        assert!(
            mid < open[1] && mid > floor[1] + 20.0,
            "folding from its share, not its floor: {} from {} (floor {})",
            mid,
            open[1],
            floor[1]
        );
        settle(&app);
        settle(&app);
        let folded = heights(&app);
        assert!(folded[1] < floor[1], "folded: {folded:?}");

        app.set_left_stack_tab("snapshots".into());
        settle(&app);
        app.set_collapsed_snapshots(false);
        after(&app, 0);
        after(&app, 10);
        let opening = snap_h(&app);
        assert!(
            opening > folded[1] && opening < open[1],
            "opening: {} from {} toward {}",
            opening,
            folded[1],
            open[1]
        );
        settle(&app);
        settle(&app);
        let back = heights(&app);
        for ((b, o), id) in back.iter().zip(&open).zip(SECTIONS) {
            near(*b, *o, id);
        }
    }

    /// An opening interrupted by a resize lands on the share the
    /// pane has now, without a step at the end.
    #[test]
    fn an_opening_lands_on_the_share_the_pane_has_now() {
        let app = pane(60, 60);
        sized(&app, 900.0);
        app.set_collapsed_snapshots(true);
        settle(&app);
        settle(&app);
        sized(&app, 1600.0);
        let steps = opening(&app);
        lands_without_a_step(&app, &steps, "reopened after a resize");

        let app = pane(60, 60);
        sized(&app, 1600.0);
        let share = heights(&app)[1];
        let app = pane_folded(60, 60, true);
        sized(&app, 1600.0);
        let steps = opening(&app);
        lands_without_a_step(&app, &steps, "first opened");
        near(*steps.last().unwrap(), share, "its share");
    }

    /// A lone tab's list takes the pane it is given, growing and
    /// shrinking with the window: alone on its tab it fills the
    /// pane, and the pane itself has nothing to wheel past.
    #[test]
    fn a_lone_list_takes_the_height_the_pane_has() {
        let app = pane(60, 60);
        app.set_left_stack_tab("history".into());
        settle(&app);
        sized(&app, 500.0);
        let at500 = section(&app, "history-section");
        sized(&app, 300.0);
        let at300 = section(&app, "history-section");
        assert!(
            at300.1 < at500.1 - 50.0,
            "history shrinks with the pane: {} at 300, {} at 500",
            at300.1,
            at500.1
        );
        sized(&app, 1600.0);
        let at1600 = section(&app, "history-section");
        assert!(
            at1600.1 > at500.1 + 100.0,
            "history grows with the pane: {} at 500, {} at 1600",
            at500.1,
            at1600.1
        );
    }

    /// A drag on the edge over a section whose neighbour the tabs
    /// keep off the pane moves nothing and writes nothing.
    #[test]
    fn a_drag_on_a_dead_edge_writes_nothing() {
        let app = pane(60, 60);
        sized(&app, 1600.0);
        let (x, y) = gap_above(&app, "snapshots-section");
        let before = section(&app, "snapshots-section").1;
        drag(&app, &[(x, y), (x, y + 20.0), (x, y + 40.0)]);
        settle(&app);
        tick(&app);
        assert!(
            read(&app).is_empty(),
            "a drag on a dead edge writes nothing"
        );
        near(
            section(&app, "snapshots-section").1,
            before,
            "snapshots unmoved",
        );
    }
}
