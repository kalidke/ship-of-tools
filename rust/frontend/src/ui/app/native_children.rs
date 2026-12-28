//! The window_minimized target's children and parent: the start its two children share, the State fixtures' own
//! child, and the parent that runs both.

use super::tests::{fixture_cli, FixtureHome, NativeProgressLedger, HOST};
use super::*;
use std::io::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use winit::event_loop::EventLoop;

/// A harness ticker counts pending work before posting its unit-valued event.
#[derive(Clone, Default)]
pub(super) struct HarnessTick(Arc<std::sync::atomic::AtomicUsize>);

impl HarnessTick {
    pub(super) fn post(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Release);
    }

    pub(super) fn dispatch<D>(
        &self,
        driver: &mut D,
        forward: impl FnOnce(&mut D),
        work: impl FnOnce(&mut D, usize),
    ) {
        forward(driver);
        let count = self.0.swap(0, std::sync::atomic::Ordering::AcqRel);
        if count > 0 {
            work(driver, count);
        }
    }
}

const FIXTURES_BOUND: Duration = Duration::from_secs(120);
/// The three phases (2 s, 20 s, 600 s), their native transitions, the final drain and the first frames, with room.
const WORKLOAD_BOUND: Duration = Duration::from_secs(780);

/// The start the window_minimized target's two children share: the fixture home, the "not runnable here" panic hook,
/// an event loop and an App on one synthetic host with test-owned startup inputs. The close and pane children build
/// their own.
pub(super) struct NativeChild {
    pub(super) _home: FixtureHome,
    pub(super) event_loop: EventLoop<()>,
    pub(super) app: App,
    pub(super) outgoing: tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
    pub(super) inputs: crate::ui::init::NativeStartupInputs,
}

pub(super) fn native_child(ledger: Arc<Mutex<NativeProgressLedger>>) -> Result<NativeChild> {
    let home = FixtureHome::enter()?;
    // A session with no usable display or GPU fails inside wgpu with a panic; say it is not runnable here.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info.to_string();
        if ["Surface::configure", "device is lost", "wgpu"]
            .iter()
            .any(|w| message.contains(w))
        {
            println!(
                "window-progress not runnable here: {}",
                message.lines().next().unwrap_or_default()
            );
            let _ = std::io::stdout().flush();
        }
        previous(info);
    }));
    let event_loop = EventLoop::new().map_err(|e| anyhow::anyhow!("not runnable here: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let (evt_tx, evt_rx) = std::sync::mpsc::channel();
    let (req_tx, outgoing) = tokio::sync::mpsc::unbounded_channel();
    let app = App::new(
        evt_rx,
        None,
        fixture_cli(),
        evt_tx,
        vec![(HOST.to_string(), req_tx)],
        None,
        crate::lease::Leases::new(true, Vec::new()),
        MainWake::new(event_loop.create_proxy()),
    );
    let inputs = crate::ui::init::NativeStartupInputs {
        resume: crate::ui::persist::resume::GlobalState {
            window_w: Some(640.0),
            window_h: Some(480.0),
            ..Default::default()
        },
        topology: None,
        settings: Settings::default(),
        keybindings: KeyBindings::defaults(),
        ledger,
    };
    Ok(NativeChild { _home: home, event_loop, app, outgoing, inputs })
}

/// The State fixtures of the result-routing, badge, account, canonical-row, Monitor and REPL drawer commits. They
/// rewire State (its event receiver, its connections, its active host), so they run in a child and window of their
/// own, never on the workload's State.
struct FixturesDriver {
    app: App,
    outcome: Option<Result<()>>,
}

impl ApplicationHandler for FixturesDriver {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.app.resumed(event_loop);
        if self.outcome.is_some() {
            return;
        }
        self.outcome = Some(match self.app.state.as_mut() {
            Some(state) => run_state_fixtures(state),
            None => Err(anyhow::anyhow!("not runnable here: native App/State startup did not complete")),
        });
        // The page's keys through the window's own wiring (a press, a frame, the focus event), where the page still shows.
        if self.outcome.as_ref().is_some_and(|r| r.is_ok()) {
            let result = a_page_key_runs_through_the_windows_own_wiring(&mut self.app, event_loop);
            println!("state-fixture name=a_page_key_runs_through_the_windows_own_wiring ok={}", result.is_ok());
            if let Err(e) = &result {
                println!("state-fixture name=a_page_key_runs_through_the_windows_own_wiring: {e}");
            }
            self.outcome = Some(result);
        }
        // The return from another program after a click into the page, which the App's own event handler tells.
        if self.outcome.as_ref().is_some_and(|r| r.is_ok()) {
            let result = the_page_a_click_gave_the_keys_has_them_again_when_the_window_regains_the_focus(&mut self.app, event_loop);
            println!("state-fixture name=the_page_a_click_gave_the_keys_has_them_again_when_the_window_regains_the_focus ok={}", result.is_ok());
            if let Err(e) = &result {
                println!("state-fixture name=the_page_a_click_gave_the_keys_has_them_again_when_the_window_regains_the_focus: {e}");
            }
            self.outcome = Some(result);
        }
        // The fixture that needs the App's own event handler, after the State's, on the State they left.
        if self.outcome.as_ref().is_some_and(|r| r.is_ok()) {
            let result = a_loss_of_focus_ends_a_drag_over_a_pdf_page(&mut self.app, event_loop);
            println!("state-fixture name=a_loss_of_focus_ends_a_drag_over_a_pdf_page ok={}", result.is_ok());
            self.outcome = Some(result);
        }
        // The window's key told by a page in the preview needs the loop's handle, which only this driver holds.
        if self.outcome.as_ref().is_some_and(|r| r.is_ok()) {
            let result = match self.app.state.as_mut() {
                Some(state) => state.a_window_chord_from_the_page_runs_its_action(event_loop),
                None => Err(anyhow::anyhow!("no State")),
            };
            println!("state-fixture name=a_window_chord_from_the_page_runs_its_action ok={}", result.is_ok());
            if let Err(e) = &result {
                println!("state-fixture name=a_window_chord_from_the_page_runs_its_action: {e}");
            }
            self.outcome = Some(result);
        }
        // Escape told by a page in the preview needs the loop's handle too.
        if self.outcome.as_ref().is_some_and(|r| r.is_ok()) {
            let result = match self.app.state.as_mut() {
                Some(state) => state.an_escape_from_the_page_undoes_the_maximized_pane_then_the_wide_preview(event_loop),
                None => Err(anyhow::anyhow!("no State")),
            };
            println!("state-fixture name=an_escape_from_the_page_undoes_the_maximized_pane_then_the_wide_preview ok={}", result.is_ok());
            if let Err(e) = &result {
                println!("state-fixture name=an_escape_from_the_page_undoes_the_maximized_pane_then_the_wide_preview: {e}");
            }
            self.outcome = Some(result);
        }
        // Four keys typed in a pane that takes no text, through the window's key path, need the loop's handle.
        for (name, fixture) in [
            ("four_keys_in_a_pane_that_takes_no_text_go_to_the_agent_pane", State::four_keys_in_a_pane_that_takes_no_text_go_to_the_agent_pane as fn(&mut State, &ActiveEventLoop) -> Result<()>),
            ("four_keys_that_are_not_a_sentence_run_their_bindings", State::four_keys_that_are_not_a_sentence_run_their_bindings),
            ("a_saves_answer_after_a_switch_settles_the_edit_that_asked", State::a_saves_answer_after_a_switch_settles_the_edit_that_asked),
            ("held_window_chord_repeats_stop_at_the_window", State::held_window_chord_repeats_stop_at_the_window),
            ("a_held_key_that_is_no_window_chord_still_repeats", State::a_held_key_that_is_no_window_chord_still_repeats),
            ("held_repeating_actions_act_again", State::held_repeating_actions_act_again),
            ("the_keys_that_scroll_the_preview_show_in_the_last_key_cell", State::the_keys_that_scroll_the_preview_show_in_the_last_key_cell),
            ("a_repeat_follows_its_press", State::a_repeat_follows_its_press),
            ("the_session_keys_switch_from_another_pane_and_keep_the_open_edit", State::the_session_keys_switch_from_another_pane_and_keep_the_open_edit),
            ("the_help_chord_told_from_a_page_shows_the_actions_box_over_it", State::the_help_chord_told_from_a_page_shows_the_actions_box_over_it),
            ("a_click_into_the_page_moves_the_focus_to_its_pane_and_a_click_outside_moves_it_back", State::a_click_into_the_page_moves_the_focus_to_its_pane_and_a_click_outside_moves_it_back),
            ("a_click_outside_gives_the_focus_back_after_the_page_was_hidden", State::a_click_outside_gives_the_focus_back_after_the_page_was_hidden),
            ("a_click_into_the_page_is_heard_before_the_press_that_follows_it", State::a_click_into_the_page_is_heard_before_the_press_that_follows_it),
            ("the_pane_a_click_left_is_forgotten_when_the_focus_moves_and_unused_when_not_drawn", State::the_pane_a_click_left_is_forgotten_when_the_focus_moves_and_unused_when_not_drawn),
            ("a_chord_held_while_its_modifiers_are_let_go_stays_the_windows", State::a_chord_held_while_its_modifiers_are_let_go_stays_the_windows),
            ("a_copy_chord_with_nothing_selected_reaches_no_program", State::a_copy_chord_with_nothing_selected_reaches_no_program),
            ("the_actions_that_pass_their_key_on", State::the_actions_that_pass_their_key_on),
            ("a_projects_mode_lists_the_persons_top_level_then_other_projects_then_every_session_in_the_sandbox", State::a_projects_mode_lists_the_persons_top_level_then_other_projects_then_every_session_in_the_sandbox),
            ("a_cycle_is_opened_by_key_presses_and_no_further_by_itself", State::a_cycle_is_opened_by_key_presses_and_no_further_by_itself),
            ("the_tree_follows_what_the_hub_tells_with_no_key_pressed", State::the_tree_follows_what_the_hub_tells_with_no_key_pressed),
            ("one_read_of_the_tree_is_out_at_a_time", State::one_read_of_the_tree_is_out_at_a_time),
            ("p_enters_the_projects_mode_and_shift_p_pins", State::p_enters_the_projects_mode_and_shift_p_pins),
            ("shift_arrows_choose_a_top_level_project_in_the_projects_tree", State::shift_arrows_choose_a_top_level_project_in_the_projects_tree),
            ("enter_on_a_sandbox_session_shows_it", State::enter_on_a_sandbox_session_shows_it),
            ("a_cursor_on_a_projects_row_asks_the_daemon_for_nothing", State::a_cursor_on_a_projects_row_asks_the_daemon_for_nothing),
            ("the_hubs_connection_down_keeps_a_held_tree_and_says_so_and_its_return_reads_again", State::the_hubs_connection_down_keeps_a_held_tree_and_says_so_and_its_return_reads_again),
            ("primary_arrows_move_the_keys_between_the_tree_and_the_overview_and_escape_gives_them_back", State::primary_arrows_move_the_keys_between_the_tree_and_the_overview_and_escape_gives_them_back),
            ("the_overview_passes_the_preview_pages_chords_and_tab_stays_the_pages", State::the_overview_passes_the_preview_pages_chords_and_tab_stays_the_pages),
            ("a_switch_or_a_typing_burst_in_projects_mode_puts_the_cursor_on_the_shown_sessions_row", State::a_switch_or_a_typing_burst_in_projects_mode_puts_the_cursor_on_the_shown_sessions_row),
            ("the_overview_never_comes_up_over_a_pane_that_has_the_keys", State::the_overview_never_comes_up_over_a_pane_that_has_the_keys),
            ("primary_p_goes_into_the_projects_mode_and_out_of_it_from_every_pane", State::primary_p_goes_into_the_projects_mode_and_out_of_it_from_every_pane),
            ("a_sentence_typed_in_the_tree_leaves_the_way_out_of_the_mode_as_it_was", State::a_sentence_typed_in_the_tree_leaves_the_way_out_of_the_mode_as_it_was),
            ("the_projects_mode_gives_the_session_strips_rows_to_the_panes", State::the_projects_mode_gives_the_session_strips_rows_to_the_panes),
            ("with_the_projects_row_closed_a_switch_reaches_the_shown_session_and_a_sentence_no_agent", State::with_the_projects_row_closed_a_switch_reaches_the_shown_session_and_a_sentence_no_agent),
            ("a_switch_of_session_in_the_mode_keeps_it", State::a_switch_of_session_in_the_mode_keeps_it),
            ("the_address_says_keys_exactly_while_the_page_has_them", State::the_address_says_keys_exactly_while_the_page_has_them),
            ("a_click_into_the_overview_gives_it_the_keys_and_the_address_says_so", State::a_click_into_the_overview_gives_it_the_keys_and_the_address_says_so),
            ("the_mode_left_with_the_keys_in_the_overview_gives_them_back", State::the_mode_left_with_the_keys_in_the_overview_gives_them_back),
            ("the_overview_shows_while_the_cursor_walks_the_tree", State::the_overview_shows_while_the_cursor_walks_the_tree),
            ("the_page_is_told_where_the_keys_are_in_the_frame_that_moves_them", State::the_page_is_told_where_the_keys_are_in_the_frame_that_moves_them),
            ("under_the_overview_no_key_reaches_the_hidden_edit_or_the_hidden_agent", State::under_the_overview_no_key_reaches_the_hidden_edit_or_the_hidden_agent),
            ("a_return_to_the_mode_tells_the_page_the_address_that_is_true", State::a_return_to_the_mode_tells_the_page_the_address_that_is_true),
            ("a_press_takes_the_overviews_keys_and_the_windows_focus_gives_them_back", State::a_press_takes_the_overviews_keys_and_the_windows_focus_gives_them_back),
            ("a_switch_to_a_placed_session_puts_the_cursor_on_its_first_row_under_its_project", State::a_switch_to_a_placed_session_puts_the_cursor_on_its_first_row_under_its_project),
            ("a_session_shown_before_it_is_listed_takes_the_cursor_and_the_keys_when_it_is_listed_and_not_after_a_move", State::a_session_shown_before_it_is_listed_takes_the_cursor_and_the_keys_when_it_is_listed_and_not_after_a_move),
            ("a_session_is_placed_from_the_tree_and_listed_under_its_project", State::a_session_is_placed_from_the_tree_and_listed_under_its_project),
            ("the_place_key_on_a_session_holds_it_and_puts_the_cursor_on_its_suggestion", State::the_place_key_on_a_session_holds_it_and_puts_the_cursor_on_its_suggestion),
            ("escape_lets_a_held_session_go_before_it_undoes_a_layer", State::escape_lets_a_held_session_go_before_it_undoes_a_layer),
            ("primary_enter_goes_to_the_projects_chat_and_gives_its_agent_the_keys", State::primary_enter_goes_to_the_projects_chat_and_gives_its_agent_the_keys),
            ("primary_enter_asks_before_it_starts_a_projects_chat_on_the_hub_and_then_goes_to_it", State::primary_enter_asks_before_it_starts_a_projects_chat_on_the_hub_and_then_goes_to_it),
            ("no_project_is_sent_to_a_daemon_whose_hello_does_not_keep_projects", State::no_project_is_sent_to_a_daemon_whose_hello_does_not_keep_projects),
            ("an_end_an_absence_and_a_second_press_meet", State::an_end_an_absence_and_a_second_press_meet),
            ("the_line_that_asks_for_a_second_press_goes_with_any_other_key", State::the_line_that_asks_for_a_second_press_goes_with_any_other_key),
            ("a_computer_that_does_not_answer_keeps_its_rows_and_the_cursor", State::a_computer_that_does_not_answer_keeps_its_rows_and_the_cursor),
            ("a_sentence_reaches_no_agent_that_is_out_of_sight", State::a_sentence_reaches_no_agent_that_is_out_of_sight),
            ("what_is_typed_after_an_end_reaches_no_other_session", State::what_is_typed_after_an_end_reaches_no_other_session),
            ("an_enter_after_an_end_is_the_persons_act_where_no_text_came_before_it", State::an_enter_after_an_end_is_the_persons_act_where_no_text_came_before_it),
            ("a_question_or_an_edit_at_an_end_keeps_what_is_not_the_sessions", State::a_question_or_an_edit_at_an_end_keeps_what_is_not_the_sessions),
            ("a_chat_that_opens_takes_no_keys_from_a_question", State::a_chat_that_opens_takes_no_keys_from_a_question),
            ("nothing_takes_the_keys_from_a_question_by_itself", State::nothing_takes_the_keys_from_a_question_by_itself),
            ("a_second_start_waits_for_the_one_that_is_out", State::a_second_start_waits_for_the_one_that_is_out),
            ("words_typed_while_a_chat_is_started_reach_no_other_session", State::words_typed_while_a_chat_is_started_reach_no_other_session),
            ("a_started_chat_takes_no_keys_from_a_pane_the_person_moved_them_to", State::a_started_chat_takes_no_keys_from_a_pane_the_person_moved_them_to),
            ("the_status_line_says_how_a_hold_ended", State::the_status_line_says_how_a_hold_ended),
            ("leaving_the_mode_by_its_key_leaves_it_for_every_session_visited_in_it", State::leaving_the_mode_by_its_key_leaves_it_for_every_session_visited_in_it),
            ("a_chat_that_cannot_be_attached_gives_no_pane_the_keys", State::a_chat_that_cannot_be_attached_gives_no_pane_the_keys),
            ("the_start_questions_answer_is_not_sent_to_a_hub_that_has_gone", State::the_start_questions_answer_is_not_sent_to_a_hub_that_has_gone),
            ("escape_with_a_session_held_leaves_the_previews_selection", State::escape_with_a_session_held_leaves_the_previews_selection),
            ("a_held_session_is_not_placed_by_a_daemon_that_has_come_to_keep_no_projects", State::a_held_session_is_not_placed_by_a_daemon_that_has_come_to_keep_no_projects),
            ("the_shown_sessions_row_moving_does_not_put_the_overview_over_its_agent_pane", State::the_shown_sessions_row_moving_does_not_put_the_overview_over_its_agent_pane),
            ("a_place_opens_as_its_files_with_the_projects_chat_in_the_agent_pane", State::a_place_opens_as_its_files_with_the_projects_chat_in_the_agent_pane),
            ("right_on_an_opened_place_lists_it_again_and_on_one_not_opened_says_how_to_open_it", State::right_on_an_opened_place_lists_it_again_and_on_one_not_opened_says_how_to_open_it),
            ("a_places_folders_open_by_their_own_listing_and_leave_the_files_tree_alone", State::a_places_folders_open_by_their_own_listing_and_leave_the_files_tree_alone),
            ("a_place_is_opened_only_through_the_hub_and_read_only_by_the_node_ids_the_hub_gave", State::a_place_is_opened_only_through_the_hub_and_read_only_by_the_node_ids_the_hub_gave),
            ("inside_a_place_the_panes_show_while_its_chat_is_shown_and_the_overview_otherwise", State::inside_a_place_the_panes_show_while_its_chat_is_shown_and_the_overview_otherwise),
            ("the_preview_follows_the_cursor_onto_a_places_file_only_while_its_chat_is_shown", State::the_preview_follows_the_cursor_onto_a_places_file_only_while_its_chat_is_shown),
            ("opening_a_place_shows_its_chat_and_leaves_the_cursor_on_the_place", State::opening_a_place_shows_its_chat_and_leaves_the_cursor_on_the_place),
            ("a_place_opens_only_once_its_whole_address_was_drawn", State::a_place_opens_only_once_its_whole_address_was_drawn),
            ("a_place_whose_address_changed_is_not_opened_and_its_row_says_so", State::a_place_whose_address_changed_is_not_opened_and_its_row_says_so),
            ("every_key_of_the_navigation_pane_answers_on_every_kind_of_row", State::every_key_of_the_navigation_pane_answers_on_every_kind_of_row),
            ("the_status_lines_words_about_a_place_go_when_it_opens", State::the_status_lines_words_about_a_place_go_when_it_opens),
            ("a_late_reply_changes_the_rows_words_and_nothing_else", State::a_late_reply_changes_the_rows_words_and_nothing_else),
            ("a_place_in_a_chat_that_cannot_be_shown_stays_closed_and_the_reason_is_said", State::a_place_in_a_chat_that_cannot_be_shown_stays_closed_and_the_reason_is_said),
            ("the_cursors_row_is_read_whole_whatever_it_is_of_and_a_cut_listings_last_row_previews_nothing", State::the_cursors_row_is_read_whole_whatever_it_is_of_and_a_cut_listings_last_row_previews_nothing),
            ("a_chat_already_shown_is_not_switched_to_again", State::a_chat_already_shown_is_not_switched_to_again),
            ("the_keys_open_a_goal_and_ask_no_daemon", State::the_keys_open_a_goal_and_ask_no_daemon),
            ("a_goals_row_tells_the_overview_its_goal_and_a_tasks_row_its_task", State::a_goals_row_tells_the_overview_its_goal_and_a_tasks_row_its_task),
            ("a_place_opens_in_the_shown_chat_and_says_when_its_chats_have_ended", State::a_place_opens_in_the_shown_chat_and_says_when_its_chats_have_ended),
            ("enter_opens_an_ended_chat_again_and_says_whether_its_conversation_came_back", State::enter_opens_an_ended_chat_again_and_says_whether_its_conversation_came_back),
            ("primary_enter_goes_to_the_chat_the_person_means", State::primary_enter_goes_to_the_chat_the_person_means),
            ("primary_n_asks_and_starts_one_more_chat_whatever_runs", State::primary_n_asks_and_starts_one_more_chat_whatever_runs),
            ("primary_shift_x_twice_ends_a_chat_and_its_row_stays_marked_ended", State::primary_shift_x_twice_ends_a_chat_and_its_row_stays_marked_ended),
            ("an_ended_chat_is_deleted_only_after_the_question_and_only_there", State::an_ended_chat_is_deleted_only_after_the_question_and_only_there),
            ("a_projects_chat_is_ended_opened_again_and_deleted_from_its_row", State::a_projects_chat_is_ended_opened_again_and_deleted_from_its_row),
            ("the_queues_key_shows_one_sessions_questions_then_every_sessions_then_closes", State::the_queues_key_shows_one_sessions_questions_then_every_sessions_then_closes),
            ("the_queue_has_its_whole_place_over_any_drawer", State::the_queue_has_its_whole_place_over_any_drawer),
            ("the_drawer_beneath_the_queue_is_back_as_it_was", State::the_drawer_beneath_the_queue_is_back_as_it_was),
            ("the_queue_over_the_overview_gives_it_back_its_row", State::the_queue_over_the_overview_gives_it_back_its_row),
            ("what_closes_the_queue_and_what_leaves_it_open", State::what_closes_the_queue_and_what_leaves_it_open),
            ("words_typed_over_the_queue_reach_no_agent", State::words_typed_over_the_queue_reach_no_agent),
            ("help_over_the_queue_gives_the_keys_back_to_the_pane_beneath_it", State::help_over_the_queue_gives_the_keys_back_to_the_pane_beneath_it),
            ("the_help_box_over_the_page_stays_a_box", State::the_help_box_over_the_page_stays_a_box),
            ("where_the_queue_cannot_show_its_key_says_why", State::where_the_queue_cannot_show_its_key_says_why),
            ("the_widgets_key_shows_the_sessions_then_every_sessions", State::the_widgets_key_shows_the_sessions_then_every_sessions),
            ("the_widgets_drawer_is_the_hubs_page_where_it_gives_one", State::the_widgets_drawer_is_the_hubs_page_where_it_gives_one),
            ("the_quit_chord_asks_from_a_programs_pane", State::the_quit_chord_asks_from_a_programs_pane),
        ] {
            if self.outcome.as_ref().is_some_and(|r| r.is_ok()) {
                let result = match self.app.state.as_mut() {
                    Some(state) => fixture(state, event_loop),
                    None => Err(anyhow::anyhow!("no State")),
                };
                println!("state-fixture name={name} ok={}", result.is_ok());
                if let Err(e) = &result {
                    println!("state-fixture name={name}: {e}");
                }
                self.outcome = Some(result);
            }
        }
        // Last: the close it starts ends the loop.
        if self.outcome.as_ref().is_some_and(|r| r.is_ok()) {
            let result = a_close_request_cuts_in_first(&mut self.app, event_loop);
            println!("state-fixture name=a_close_request_cuts_in_first ok={}", result.is_ok());
            self.outcome = Some(result);
        }
        event_loop.exit();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.app.window_event(event_loop, id, event);
    }
}

/// A window key told by a page in the preview, a press on the window and the window's regained focus, each through the
/// handler's own path (`redraw_requested`, `mouse_input`, `WindowEvent::Focused`): with another pane focused as the page tells
/// its key, the Julia drawer key from the page opens the Julia drawer and takes the keys back; a press takes them back; the regained
/// focus gives them to the page again where the pane is focused.
fn a_page_key_runs_through_the_windows_own_wiring(app: &mut App, event_loop: &winit::event_loop::ActiveEventLoop) -> Result<()> {
    use crate::ui::home_drive::recorder::Call;
    let state = app.state.as_mut().ok_or_else(|| anyhow::anyhow!("no State"))?;
    let id = state.window.id();
    let (_sent, made, probe) = state.pane_page_shown()?;
    anyhow::ensure!(probe.calls().contains(&Call::Show), "the page was not shown: {:?}", probe.calls());
    let frames = |state: &mut State| -> Result<()> {
        for _ in 0..100 {
            crate::ui::app::handler::redraw_requested(state, event_loop);
            std::thread::sleep(Duration::from_millis(20));
            if state.pane_page.told_is_empty() { break; }
        }
        std::thread::sleep(Duration::from_millis(30));
        crate::ui::app::handler::redraw_requested(state, event_loop);
        Ok(())
    };
    // the navigation pane is focused as the page tells a chord: the page has the keys, whatever the window recorded
    anyhow::ensure!(state.help_context().web_page, "the help context does not know a page is shown");
    let ctrl_j = state.pane_chord_of(Action::ToggleReplDrawer);
    made.borrow()[0].events.push(sot_webview::Event::Chord(ctrl_j.ok_or_else(|| anyhow::anyhow!("no chord for the Julia drawer"))?));
    state.drain_pane_view();
    frames(state)?;
    anyhow::ensure!(state.layout_help.drawer() == DrawerContent::Repl && state.focus_prompts.focus() == PaneFocus::Repl, "the drawer key told from the page did not open the drawer");
    anyhow::ensure!(probe.calls().contains(&Call::FocusParent) && !probe.calls().contains(&Call::FocusView), "the keys stayed with the page after its own chord moved the focus: {:?}", probe.calls());
    // the preview focused again gives the page the keys; a press on the window takes them
    state.focus_prompts.set_focus(PaneFocus::Preview);
    std::thread::sleep(Duration::from_millis(30));
    crate::ui::app::handler::redraw_requested(state, event_loop);
    anyhow::ensure!(probe.calls().last() == Some(&Call::FocusView), "the focus on the pane did not give the page the keys: {:?}", probe.calls());
    crate::ui::input::mouse::mouse_input(state, event_loop, winit::event::ElementState::Pressed, winit::event::MouseButton::Left);
    anyhow::ensure!(probe.calls().last() == Some(&Call::FocusParent), "a press on the window did not take the keys back: {:?}", probe.calls());
    // the keys given again, the window regaining the OS focus gives the page the keys it had
    state.focus_prompts.set_focus(PaneFocus::NavTree);
    std::thread::sleep(Duration::from_millis(30));
    crate::ui::app::handler::redraw_requested(state, event_loop);
    state.focus_prompts.set_focus(PaneFocus::Preview);
    std::thread::sleep(Duration::from_millis(30));
    crate::ui::app::handler::redraw_requested(state, event_loop);
    let given = probe.calls().iter().filter(|c| **c == Call::FocusView).count();
    app.window_event(event_loop, id, WindowEvent::Focused(true));
    let state = app.state.as_mut().ok_or_else(|| anyhow::anyhow!("no State"))?;
    anyhow::ensure!(probe.calls().iter().filter(|c| **c == Call::FocusView).count() == given + 1, "the regained focus did not give the page the keys: {:?}", probe.calls());
    let _ = state;
    Ok(())
}

/// With the navigation pane focused, a click into the page (`TookKeys`), then another program and back, through the real focus
/// events: the window gives the page the keys again, once, since its record says the page has them; after a press on the window
/// has taken them back, a return gives the page none.
fn the_page_a_click_gave_the_keys_has_them_again_when_the_window_regains_the_focus(app: &mut App, event_loop: &ActiveEventLoop) -> Result<()> {
    use crate::ui::home_drive::recorder::Call;
    let state = app.state.as_mut().ok_or_else(|| anyhow::anyhow!("no State"))?;
    let id = state.window.id();
    let (_sent, made, probe) = state.pane_page_shown()?;
    state.set_focus(PaneFocus::NavTree);
    state.redraw()?;
    made.borrow()[0].events.push(sot_webview::Event::TookKeys);
    state.drain_pane_view();
    state.redraw()?;
    let given = || probe.calls().iter().filter(|c| **c == Call::FocusView).count();
    let before = given();
    let away_and_back = |app: &mut App| {
        for focused in [false, true] {
            app.window_event(event_loop, id, WindowEvent::Focused(focused));
        }
    };
    away_and_back(app);
    anyhow::ensure!(given() == before + 1, "the return gave the clicked page the keys {} times: {:?}", given() - before, probe.calls());
    let state = app.state.as_mut().ok_or_else(|| anyhow::anyhow!("no State"))?;
    anyhow::ensure!(state.focus_prompts.focus() == PaneFocus::Preview, "the return moved the focus to {:?}", state.focus_prompts.focus());
    state.take_keys_from_page();
    away_and_back(app);
    anyhow::ensure!(given() == before + 1, "the return gave the page keys a press had taken back: {:?}", probe.calls());
    Ok(())
}

/// The window's loss of focus ends a drag over a PDF page, through the real event: the pointer then moving over the page
/// selects no more than it had.
fn a_loss_of_focus_ends_a_drag_over_a_pdf_page(app: &mut App, event_loop: &ActiveEventLoop) -> Result<()> {
    let state = app.state.as_mut().ok_or_else(|| anyhow::anyhow!("no State"))?;
    let (id, canvas) = (state.window.id(), state.a_pdf_drag_is_begun()?);
    anyhow::ensure!(state.a_pdf_drag_moves_to(canvas, 0.25).as_deref() == Some("alpha"), "the drag selected {:?}", state.pdf_select.text());
    app.window_event(event_loop, id, WindowEvent::Focused(false));
    let state = app.state.as_mut().ok_or_else(|| anyhow::anyhow!("no State"))?;
    let after = state.a_pdf_drag_moves_to(canvas, 0.55);
    anyhow::ensure!(after.as_deref() == Some("alpha"), "the pointer extended a drag the loss of focus ended: {after:?}");
    Ok(())
}

/// A close request while the page fills the window cuts in first, then the close begins. Through the real
/// event, as a person's close is; it runs on the State the other fixtures left, after them.
fn a_close_request_cuts_in_first(
    app: &mut App,
    event_loop: &winit::event_loop::ActiveEventLoop,
) -> Result<()> {
    let state = app.state.as_mut().ok_or_else(|| anyhow::anyhow!("no State"))?;
    let id = state.window.id();
    let (_sent, made) = state.home_fixture(None);
    state.home_event(crate::ui::home::Event::Granted(Ok(crate::ui::home_drive::native_fixture::URL.to_string())));
    state.home_event(crate::ui::home::Event::Toggle);
    let probe = made.borrow()[0].probe.clone();
    anyhow::ensure!(state.home.shown(), "the page was not shown");
    app.window_event(event_loop, id, winit::event::WindowEvent::CloseRequested);
    let state = app.state.as_mut().ok_or_else(|| anyhow::anyhow!("no State"))?;
    anyhow::ensure!(
        probe.calls().ends_with(&[crate::ui::home_drive::recorder::Call::FocusParent, crate::ui::home_drive::recorder::Call::Hide]) && !state.home.shown(),
        "a close request: {:?}",
        probe.calls()
    );
    Ok(())
}

fn run_state_fixtures(state: &mut State) -> Result<()> {
    let fixtures: [(&str, fn(&mut State) -> Result<()>); 134] = [
        // First: the window's start-up picture is still the preview's.
        (
            "primary_u_over_the_start_picture_says_the_preview_shows_no_file",
            State::primary_u_over_the_start_picture_says_the_preview_shows_no_file,
        ),
        ("result_target_uses_host_and_listed_identity", State::result_target_uses_host_and_listed_identity),
        ("passing_a_result_row_keeps_its_badge", State::passing_a_result_row_keeps_its_badge),
        (
            "replaced_result_rejects_old_tree_attempt_before_effects",
            State::replaced_result_rejects_old_tree_attempt_before_effects,
        ),
        ("first_named_account_is_sent", State::first_named_account_is_sent),
        ("pending_result_dies_with_its_canonical_row", State::pending_result_dies_with_its_canonical_row),
        (
            "a_held_monitor_subscription_is_sent_on_each_new_connection",
            State::a_held_monitor_subscription_is_sent_on_each_new_connection,
        ),
        (
            "a_monitor_chart_is_redrawn_on_resize_and_on_return",
            State::a_monitor_chart_is_redrawn_on_resize_and_on_return,
        ),
        (
            "a_run_its_connections_end_closes_keeps_its_output",
            State::a_run_its_connections_end_closes_keeps_its_output,
        ),
        (
            "a_returning_link_reopens_the_runs_still_running",
            State::a_returning_link_reopens_the_runs_still_running,
        ),
        ("a_wheel_step_reports_presence", State::a_wheel_step_reports_presence),
        (
            "the_bars_enter_sends_page_reply_to_the_pages_host",
            State::the_bars_enter_sends_page_reply_to_the_pages_host,
        ),
        (
            "a_destroyed_session_moves_the_view_to_a_neighbor",
            State::a_destroyed_session_moves_the_view_to_a_neighbor,
        ),
        (
            "a_session_started_from_this_window_is_first_after_its_reply",
            State::a_session_started_from_this_window_is_first_after_its_reply,
        ),
        (
            "a_destroy_in_flight_and_a_dropped_row_are_handled_by_the_window",
            State::a_destroy_in_flight_and_a_dropped_row_are_handled_by_the_window,
        ),
        ("a_rows_drawing_stays_with_its_row", State::a_rows_drawing_stays_with_its_row),
        ("a_notice_stays_with_its_file", State::a_notice_stays_with_its_file),
        ("a_text_selections_reply_stays_off_the_box", State::a_text_selections_reply_stays_off_the_box),
        ("a_drawing_refusal_is_boxed_and_leaves_the_status_line", State::a_drawing_refusal_is_boxed_and_leaves_the_status_line),
        ("a_shown_pdf_page_is_the_drawing_base_by_its_page", State::a_shown_pdf_page_is_the_drawing_base_by_its_page),
        ("a_drag_over_a_pdf_page_selects_marks_and_copies_its_words", State::a_drag_over_a_pdf_page_selects_marks_and_copies_its_words),
        (
            "a_preview_message_is_on_the_status_line_and_boxed_and_a_row_switch_drops_it",
            State::a_preview_message_is_on_the_status_line_and_boxed_and_a_row_switch_drops_it,
        ),
        ("a_rows_drawer_stays_with_its_row", State::a_rows_drawer_stays_with_its_row),
        ("a_rows_drawer_height_stays_with_its_row", State::a_rows_drawer_height_stays_with_its_row),
        (
            "a_row_left_before_its_preview_came_back_shows_its_own",
            State::a_row_left_before_its_preview_came_back_shows_its_own,
        ),
        (
            "an_svg_preview_is_a_raster_and_a_broken_one_is_its_text",
            State::an_svg_preview_is_a_raster_and_a_broken_one_is_its_text,
        ),
        (
            "a_page_of_math_is_drawn_by_the_worker_in_one_batch",
            State::a_page_of_math_is_drawn_by_the_worker_in_one_batch,
        ),
        (
            "a_table_cells_formula_is_drawn_and_one_that_will_not_draw_shows_its_source",
            State::a_table_cells_formula_is_drawn_and_one_that_will_not_draw_shows_its_source,
        ),
        ("a_formula_is_sized_by_the_pane_it_is_seen_in", State::a_formula_is_sized_by_the_pane_it_is_seen_in),
        ("a_formulas_reply_moves_nothing_a_person_looks_at", State::a_formulas_reply_moves_nothing_a_person_looks_at),
        (
            "a_chat_of_200_messages_scrolls_posts_and_recovers",
            State::a_chat_of_200_messages_scrolls_posts_and_recovers,
        ),
        (
            "a_chats_pictures_show_and_one_opens_in_the_preview",
            State::a_chats_pictures_show_and_one_opens_in_the_preview,
        ),
        ("the_chat_drawer_beneath_the_queue_stays_as_it_was", State::the_chat_drawer_beneath_the_queue_stays_as_it_was),
        (
            "a_count_is_drawn_apart_from_the_name_and_not_for_the_channel_a_drawer_reads",
            State::a_count_is_drawn_apart_from_the_name_and_not_for_the_channel_a_drawer_reads,
        ),
        (
            "a_count_shows_on_the_strip_the_list_and_the_border_and_the_drawer_clears_it",
            State::a_count_shows_on_the_strip_the_list_and_the_border_and_the_drawer_clears_it,
        ),
        (
            "a_full_height_drawer_shrinks_only_for_an_answer_that_is_the_preview",
            State::a_full_height_drawer_shrinks_only_for_an_answer_that_is_the_preview,
        ),
        (
            "a_paste_in_the_connect_step_is_a_token_and_never_the_draft",
            State::a_paste_in_the_connect_step_is_a_token_and_never_the_draft,
        ),
        (
            "a_preview_scroll_moves_over_frames_and_comes_to_rest",
            State::a_preview_scroll_moves_over_frames_and_comes_to_rest,
        ),
        ("a_repl_wheel_tick_rolls_a_row_at_a_time", State::a_repl_wheel_tick_rolls_a_row_at_a_time),
        (
            "primary_u_over_a_chat_picture_keeps_its_words_through_a_relist_until_the_hold_ends",
            State::primary_u_over_a_chat_picture_keeps_its_words_through_a_relist_until_the_hold_ends,
        ),
        (
            "the_connection_line_never_says_connected_for_a_computer_whose_link_is_down",
            State::the_connection_line_never_says_connected_for_a_computer_whose_link_is_down,
        ),
        (
            "a_reconnect_ends_a_disconnect_line_that_carried_a_word",
            State::a_reconnect_ends_a_disconnect_line_that_carried_a_word,
        ),
        (
            "a_refetch_failure_is_said_by_whose_request_it_answers",
            State::a_refetch_failure_is_said_by_whose_request_it_answers,
        ),
        ("an_edit_view_follows_its_cursor", State::an_edit_view_follows_its_cursor),
        ("an_edit_footer_says_what_the_edit_is", State::an_edit_footer_says_what_the_edit_is),
        (
            "a_row_of_wide_tables_arrives_without_shaping_them_in_its_first_frame",
            State::a_row_of_wide_tables_arrives_without_shaping_them_in_its_first_frame,
        ),
        ("a_page_of_tables_shapes_only_the_rows_in_view", State::a_page_of_tables_shapes_only_the_rows_in_view),
        (
            "the_update_mark_is_drawn_for_this_computers_own_daemon",
            State::the_update_mark_is_drawn_for_this_computers_own_daemon,
        ),
        (
            "a_hub_link_mark_is_drawn_for_a_computer_whose_link_is_down",
            State::a_hub_link_mark_is_drawn_for_a_computer_whose_link_is_down,
        ),
        ("the_root_row_says_why_the_hub_gave_no_tree_and_unchanged_keeps_the_rows", State::the_root_row_says_why_the_hub_gave_no_tree_and_unchanged_keeps_the_rows),
        ("a_return_checks_its_parked_file_once", State::a_return_checks_its_parked_file_once),
        ("what_the_preview_shows_is_reported_to_the_daemon", State::what_the_preview_shows_is_reported_to_the_daemon),
        ("a_return_keeps_equal_bytes_and_replaces_changed_bytes", State::a_return_keeps_equal_bytes_and_replaces_changed_bytes),
        ("a_return_checks_only_the_file_on_screen", State::a_return_checks_only_the_file_on_screen),
        ("a_return_yields_to_existing_reads", State::a_return_yields_to_existing_reads),
        ("a_return_checks_only_a_drawn_preview", State::a_return_checks_only_a_drawn_preview),
        ("a_queued_read_survives_a_failed_dial", State::a_queued_read_survives_a_failed_dial),
        ("a_return_preserves_image_calibration", State::a_return_preserves_image_calibration),
        ("a_paged_raster_keeps_its_zoom_on_return", State::a_paged_raster_keeps_its_zoom_on_return),
        ("restoring_the_active_session_skips_the_check", State::restoring_the_active_session_skips_the_check),
        ("a_return_waits_for_the_departed_rows_check", State::a_return_waits_for_the_departed_rows_check),
        ("a_preamble_on_another_host_suppresses_the_return", State::a_preamble_on_another_host_suppresses_the_return),
        ("a_return_uses_only_the_current_connection", State::a_return_uses_only_the_current_connection),
        ("a_replaced_folder_keeps_its_installed_page", State::a_replaced_folder_keeps_its_installed_page),
        ("a_close_dialog_covers_the_returned_preview", State::a_close_dialog_covers_the_returned_preview),
        ("a_pdf_pages_reply_and_notice_are_its_own", State::a_pdf_pages_reply_and_notice_are_its_own),
        ("a_departing_pdf_request_says_nothing_in_the_session_entered", State::a_departing_pdf_request_says_nothing_in_the_session_entered),
        ("home_base_round_trip", State::home_base_round_trip),
        ("a_resize_sets_the_bounds_shown_or_hidden_in_the_window", State::a_resize_sets_the_bounds_shown_or_hidden_in_the_window),
        ("an_unavailable_view_opens_the_home_page_in_the_browser", State::an_unavailable_view_opens_the_home_page_in_the_browser),
        ("the_home_page_shows_through_the_helper_under_x11", State::the_home_page_shows_through_the_helper_under_x11),
        ("no_frame_is_presented_while_the_home_base_shows", State::no_frame_is_presented_while_the_home_base_shows),
        ("the_home_key_drops_an_unfired_read_mark_and_arms_one_on_the_way_back", State::the_home_key_drops_an_unfired_read_mark_and_arms_one_on_the_way_back),
        ("the_shown_report_is_covered_under_the_home_base", State::the_shown_report_is_covered_under_the_home_base),
        ("a_native_key_under_the_home_base_goes_back_to_the_page", State::a_native_key_under_the_home_base_goes_back_to_the_page),
        ("where_no_view_can_be_made_the_press_asks_the_browser_and_nothing_before", State::where_no_view_can_be_made_the_press_asks_the_browser_and_nothing_before),
        ("a_hub_that_keeps_no_page_place_is_asked_nothing_and_the_press_takes_the_browser", State::a_hub_that_keeps_no_page_place_is_asked_nothing_and_the_press_takes_the_browser),
        ("only_the_declared_hub_is_asked_for_the_home_page", State::only_the_declared_hub_is_asked_for_the_home_page),
        ("an_address_outside_the_page_is_passed_on_only_while_the_page_shows", State::an_address_outside_the_page_is_passed_on_only_while_the_page_shows),
        ("a_new_html_file_asks_the_preview_grant_on_its_rows_host", State::a_new_html_file_asks_the_preview_grant_on_its_rows_host),
        ("a_refused_page_falls_back_to_the_text_preview_with_its_words", State::a_refused_page_falls_back_to_the_text_preview_with_its_words),
        ("no_view_keeps_todays_text_preview_in_the_window", State::no_view_keeps_todays_text_preview_in_the_window),
        ("html_preview_shows_live", State::html_preview_shows_live),
        ("a_row_switch_empties_the_pane_page", State::a_row_switch_empties_the_pane_page),
        ("a_return_to_a_page_draws_none_of_its_files_text", State::a_return_to_a_page_draws_none_of_its_files_text),
        ("a_page_never_granted_shows_its_text_after_the_bound", State::a_page_never_granted_shows_its_text_after_the_bound),
        ("a_refused_page_that_changes_keeps_its_text_in_every_frame", State::a_refused_page_that_changes_keeps_its_text_in_every_frame),
        ("a_move_between_two_html_files_navigates_the_standing_view", State::a_move_between_two_html_files_navigates_the_standing_view),
        ("the_home_base_empties_the_pane_page_and_the_cut_back_asks_again", State::the_home_base_empties_the_pane_page_and_the_cut_back_asks_again),
        ("a_reply_of_another_computer_is_dropped", State::a_reply_of_another_computer_is_dropped),
        ("a_link_that_ended_loses_its_ask_and_the_return_asks_the_file_now_wanted", State::a_link_that_ended_loses_its_ask_and_the_return_asks_the_file_now_wanted),
        ("the_pane_view_tells_the_window_its_key_and_its_end", State::the_pane_view_tells_the_window_its_key_and_its_end),
        ("a_shown_page_reports_its_file_and_no_lines", State::a_shown_page_reports_its_file_and_no_lines),
        ("the_pane_page_hides_before_the_home_base_shows", State::the_pane_page_hides_before_the_home_base_shows),
        ("preview_notices_go_to_the_status_line_over_a_page", State::preview_notices_go_to_the_status_line_over_a_page),
        ("the_nav_spill_is_not_drawn_over_a_shown_page", State::the_nav_spill_is_not_drawn_over_a_shown_page),
        ("a_spilled_rows_backing_hides_what_is_beneath_it", State::a_spilled_rows_backing_hides_what_is_beneath_it),
        ("focus_onto_a_page_pane_gives_the_page_the_keys", State::focus_onto_a_page_pane_gives_the_page_the_keys),
        ("a_click_on_the_window_takes_the_keys_back", State::a_click_on_the_window_takes_the_keys_back),
        ("a_page_hidden_and_shown_again_gets_the_keys_back", State::a_page_hidden_and_shown_again_gets_the_keys_back),
        ("the_overview_follows_the_cursor_and_the_shown_sessions_row_shows_its_panes", State::the_overview_follows_the_cursor_and_the_shown_sessions_row_shows_its_panes),
        ("every_show_of_a_view_hides_the_other_two_first", State::every_show_of_a_view_hides_the_other_two_first),
        ("a_session_first_shown_from_projects_mode_previews_its_folder", State::a_session_first_shown_from_projects_mode_previews_its_folder),
        ("the_overviews_page_is_asked_of_the_hub_alone_at_its_hello", State::the_overviews_page_is_asked_of_the_hub_alone_at_its_hello),
        ("the_overview_shows_the_releases_page_whatever_the_home_page_is", State::the_overview_shows_the_releases_page_whatever_the_home_page_is),
        ("an_address_outside_the_overview_is_passed_on_only_while_it_shows", State::an_address_outside_the_overview_is_passed_on_only_while_it_shows),
        ("where_no_overview_can_be_shown_the_panes_show_on_every_row_and_the_status_says_why", State::where_no_overview_can_be_shown_the_panes_show_on_every_row_and_the_status_says_why),
        ("the_overview_is_built_at_first_need_keeps_its_page_when_the_mode_is_left_and_is_built_again_after_its_end", State::the_overview_is_built_at_first_need_keeps_its_page_when_the_mode_is_left_and_is_built_again_after_its_end),
        ("the_overview_is_back_when_the_hub_answers_after_the_views_end", State::the_overview_is_back_when_the_hub_answers_after_the_views_end),
        ("the_hub_is_read_when_the_keys_leave_the_overview_and_after_a_select", State::the_hub_is_read_when_the_keys_leave_the_overview_and_after_a_select),
        ("a_select_from_the_page_moves_the_cursor_of_its_own_window_only", State::a_select_from_the_page_moves_the_cursor_of_its_own_window_only),
        ("the_shown_report_is_covered_under_the_overview", State::the_shown_report_is_covered_under_the_overview),
        ("a_window_that_starts_in_the_mode_says_nothing_until_the_hub_answers", State::a_window_that_starts_in_the_mode_says_nothing_until_the_hub_answers),
        ("over_the_overview_the_previews_message_goes_to_the_status_line_and_no_row_spills", State::over_the_overview_the_previews_message_goes_to_the_status_line_and_no_row_spills),
        ("until_the_page_draws_the_overviews_pane_is_blank", State::until_the_page_draws_the_overviews_pane_is_blank),
        ("the_overview_fills_the_preview_and_the_agent_pane_as_one", State::the_overview_fills_the_preview_and_the_agent_pane_as_one),
        ("the_overview_follows_the_cursor_through_the_helper_under_x11", State::the_overview_follows_the_cursor_through_the_helper_under_x11),
        ("the_shipped_page_runs_in_the_overview_through_the_helper_under_x11", State::the_shipped_page_runs_in_the_overview_through_the_helper_under_x11),
        ("the_first_click_into_the_shipped_page_from_the_tree_acts", State::the_first_click_into_the_shipped_page_from_the_tree_acts),
        ("the_wheel_scrolls_the_pane_a_click_into_the_page_left", State::the_wheel_scrolls_the_pane_a_click_into_the_page_left),
        ("a_click_into_the_home_page_moves_no_focus", State::a_click_into_the_home_page_moves_no_focus),
        ("under_a_project_the_overview_names_the_project_open_and_the_shown_sessions_row_shows_its_panes", State::under_a_project_the_overview_names_the_project_open_and_the_shown_sessions_row_shows_its_panes),
        ("a_chat_that_existed_is_shown_and_the_status_line_says_it_was_there", State::a_chat_that_existed_is_shown_and_the_status_line_says_it_was_there),
        ("a_goal_that_goes_leaves_the_cursor_and_the_page_in_its_project", State::a_goal_that_goes_leaves_the_cursor_and_the_page_in_its_project),
        ("the_cursor_stays_on_a_task_a_read_finds_finished", State::the_cursor_stays_on_a_task_a_read_finds_finished),
        ("a_chat_ended_elsewhere_under_the_cursor_is_said", State::a_chat_ended_elsewhere_under_the_cursor_is_said),
        ("a_chat_that_ends_under_the_cursor_keeps_the_cursor", State::a_chat_that_ends_under_the_cursor_keeps_the_cursor),
        ("an_ended_chat_is_listed_under_its_project_and_in_no_other_list", State::an_ended_chat_is_listed_under_its_project_and_in_no_other_list),
        ("the_terminal_drawer_says_only_that_its_shell_has_ended", State::the_terminal_drawer_says_only_that_its_shell_has_ended),
        ("an_ended_shell_gives_way_to_a_new_one_at_the_next_opening", State::an_ended_shell_gives_way_to_a_new_one_at_the_next_opening),
        ("a_switch_of_session_keeps_an_ended_shells_last_screen", State::a_switch_of_session_keeps_an_ended_shells_last_screen),
        ("a_shell_that_ends_at_once_starts_once_per_opening", State::a_shell_that_ends_at_once_starts_once_per_opening),
        ("a_new_shell_starts_in_the_folder_of_the_session_shown", State::a_new_shell_starts_in_the_folder_of_the_session_shown),
        ("a_held_files_words_end_when_it_shows_and_stay_with_their_session", State::a_held_files_words_end_when_it_shows_and_stay_with_their_session),
    ];
    // Every fixture runs and reports; the child fails after the last if any failed.
    let mut failed = Vec::new();
    for (name, fixture) in fixtures {
        let result = fixture(state);
        println!("state-fixture name={name} ok={}", result.is_ok());
        if let Err(error) = result {
            eprintln!("state-fixture name={name}: {error:#}");
            failed.push(name);
        }
    }
    anyhow::ensure!(failed.is_empty(), "State fixtures failed: {}", failed.join(", "));
    Ok(())
}

pub(in crate::ui) fn state_fixtures_child() -> Result<()> {
    let NativeChild { _home, event_loop, app, outgoing: _, inputs } =
        native_child(Arc::new(Mutex::new(NativeProgressLedger::default())))?;
    let mut driver = FixturesDriver { app, outcome: None };
    crate::ui::init::with_native_startup(inputs, || event_loop.run_app(&mut driver))?;
    driver.outcome.unwrap_or_else(|| Err(anyhow::anyhow!("the State fixtures exited without a verdict")))
}

/// The window_minimized target's parent: the State fixtures and then the workload, each a child of this binary with a
/// window of its own. Their output streams straight through, so an overrun loses none of it. Both run whatever the
/// first did; then each must have exited 0 in its bound.
pub(in crate::ui) fn window_progress_parent() -> Result<()> {
    let mut failed = Vec::new();
    for (role, bound) in [("fixtures", FIXTURES_BOUND), ("workload", WORKLOAD_BOUND)] {
        let mut child = std::process::Command::new(std::env::current_exe()?)
            .args(["child", role])
            .stdin(std::process::Stdio::null())
            .spawn()?;
        match sot_platform::test_isolated::wait_until(&mut child, Instant::now() + bound) {
            Ok(status) if status.success() => println!("window-progress child={role} ok=true"),
            Ok(status) => failed.push(format!("window-progress child {role} failed: {status}")),
            Err(e) => failed.push(format!("window-progress child {role} did not finish within {bound:?}: {e}")),
        }
    }
    anyhow::ensure!(failed.is_empty(), "{}", failed.join("; "));
    Ok(())
}
