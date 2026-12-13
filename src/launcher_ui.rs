use cairo::Context;

use crate::{config::Config, data::{CountdownData, PartialMsg, PipewireStatus}, mode_calculator::Calculator, mode_dashboard::{Dashboard, is_dashboard_query}, mode_search::Search, module_extra::ExtraModule, time_of_scope::TimeOfScope, utils::{cr_color, cr_text_aligned_pango, get_color_gradient}};

pub trait LauncherModule {
    // fn recalc (&mut self);
    fn new () -> Self where Self: Sized;
    fn needs_redraw (&self) -> bool;
    fn on_activate (&mut self, query: &str);
    fn key_tab (&mut self);
    fn key_home (&mut self);
    fn key_down (&mut self);
    fn key_up (&mut self);
    fn key_enter (&mut self) -> bool;
    // fn needs_recalc (&self) -> bool;
    fn update_query (&mut self, query: &str);
    fn draw (&mut self, config: &Config, cr: &Context, rect_width: f64, rect_height: f64, x: f64, y: f64);
}


























#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LauncherMode {
    Search,
    Calculator,
    Dashboard,
}

fn mode_for_first_char(c: char, has_calculator_history: bool, fallback: LauncherMode) -> LauncherMode {
    if has_calculator_history || c.is_ascii_digit() || matches!(c, '(' | '[' | '{') {
        LauncherMode::Calculator
    } else if c.is_alphabetic() {
        LauncherMode::Search
    } else {
        fallback
    }
}

fn mode_for_query(query: &str, current_mode: LauncherMode) -> LauncherMode {
    if current_mode == LauncherMode::Calculator {
        LauncherMode::Calculator
    } else if is_dashboard_query(query) {
        LauncherMode::Dashboard
    } else {
        LauncherMode::Search
    }
}

pub struct Launcher {
    mode: LauncherMode,
    query: String,
    // base: PillModuleBase,
    search: Search,
    calculator: Calculator,
    dashboard: Dashboard,
    extra_module: ExtraModule,
    ratatoskr_connected: bool,
    dirty_ui: bool
}

macro_rules! forward_key {
    ($($method:ident($($arg:ident: $ty:ty),*)),* $(,)?) => {
        $(
            pub fn $method(&mut self $(, $arg: $ty)*) {
                match self.mode {
                    LauncherMode::Search => self.search.$method($($arg),*),
                    LauncherMode::Calculator => self.calculator.$method($($arg),*),
                    LauncherMode::Dashboard => self.dashboard.$method($($arg),*)
                };
            }
        )*
    };
}

impl Launcher {
    pub fn new () -> Launcher {
        Launcher {
            query: String::new(),
            mode: LauncherMode::Search,
            search: Search::new(),
            calculator: Calculator::new(),
            dashboard: Dashboard::new(),
            extra_module: ExtraModule::new(),
            ratatoskr_connected: false,
            dirty_ui: false
        }
    }

    pub fn needs_redraw (&self) -> bool {
        self.dirty_ui || self.extra_module.needs_redraw() ||
        match self.mode {
            LauncherMode::Search => self.search.needs_redraw(),
            LauncherMode::Calculator => self.calculator.needs_redraw(),
            LauncherMode::Dashboard => self.dashboard.needs_redraw()
        }
    }

    fn update_active_query(&mut self) {
        let previous_mode = self.mode;
        self.mode = mode_for_query(&self.query, self.mode);

        // eprintln!("Launcher mode (maybe) changed from {:?} to {:?} for query `{}`", previous_mode, self.mode, self.query);

        if previous_mode == LauncherMode::Dashboard && self.mode != LauncherMode::Dashboard {
            self.dashboard.update_query(&self.query);
        }

        if previous_mode != self.mode {
            match self.mode {
                LauncherMode::Search => self.search.on_activate(&self.query),
                LauncherMode::Calculator => self.calculator.on_activate(&self.query),
                LauncherMode::Dashboard => self.dashboard.on_activate(&self.query)
            };
        } else {
            match self.mode {
                LauncherMode::Search => self.search.update_query(&self.query),
                LauncherMode::Calculator => self.calculator.update_query(&self.query),
                LauncherMode::Dashboard => self.dashboard.update_query(&self.query)
            }
        }

        match self.mode {
            LauncherMode::Search => self.search.update_query(&self.query),
            LauncherMode::Calculator => self.calculator.update_query(&self.query),
            LauncherMode::Dashboard => self.dashboard.update_query(&self.query),
        }
    }

    fn select_mode_for_first_char(&mut self, c: char, fallback: LauncherMode) {
        if self.query.is_empty() {
            self.mode = mode_for_first_char(c, self.calculator.has_history(), fallback);
        }
    }

    pub fn update_countdown (&mut self, data: CountdownData) {
        self.extra_module.update_countdown(data);
    }

    pub fn update_pipewire (&mut self, data: PipewireStatus) {
        self.extra_module.update_pipewire(data);
    }

    pub fn handle_key_char(&mut self, c: char) {
        self.select_mode_for_first_char(c, LauncherMode::Search);
        self.query.push(c);
        self.update_active_query();
    }

    pub fn handle_key_space (&mut self) {
        self.query.push(' ');
        self.update_active_query();
    }

    pub fn handle_key_num(&mut self, c: char) {
        self.select_mode_for_first_char(c, LauncherMode::Calculator);
        self.query.push(c);
        self.update_active_query();
    }

    pub fn key_reset_query (&mut self) {
        // TODO: use here and in other methods the match logic...
        self.query = String::new();
        self.update_active_query();
    }

    pub fn key_backspace (&mut self) {
        if !self.query.is_empty() {
            self.query.pop();
            self.update_active_query();
        }
    }

    /* To replace the forward_key macro in key events management
    fn active(&mut self) -> &mut dyn LauncherModule {
        match self.mode {
            LauncherMode::Search => &mut self.search,
            LauncherMode::Calculator => &mut self.calculator,
        }
    } */

    forward_key!(
        key_tab(),
        key_home(),
        key_down(),
        key_up()
        // key_char(c: char), key_arrow(dir: Arrow),
    );

    pub fn on_activate (&mut self) {
        self.query = String::new();
        if self.mode == LauncherMode::Dashboard {
            self.dashboard.update_query(&self.query);
            self.mode = LauncherMode::Search;
        }
        match self.mode {
            LauncherMode::Search => self.search.on_activate(&self.query),
            LauncherMode::Calculator => self.calculator.on_activate(&self.query),
            LauncherMode::Dashboard => self.dashboard.on_activate(&self.query)
        };
    }

    pub fn key_enter (&mut self) -> bool {
        self.query = String::new();
        match self.mode {
            LauncherMode::Search => self.search.key_enter(),
            LauncherMode::Calculator => self.calculator.key_enter(),
            LauncherMode::Dashboard => self.dashboard.key_enter()
        }
    }

    pub fn process_new_message(&mut self, data: PartialMsg, hide_missing_ratatoskr: bool) {
        if data.resource == "ratatoskr" {
            let ratatoskr_connected = data.warning == 0.0;
            if ratatoskr_connected != self.ratatoskr_connected {
                self.ratatoskr_connected = ratatoskr_connected;
                self.dirty_ui = true;
            }
        } else {
            self.dashboard.process_new_message(data, hide_missing_ratatoskr);
        }
    }

    pub fn draw (&mut self, config: &Config, cr: &Context, rect_width: f64, rect_height: f64) {
        let _time = TimeOfScope::new("launcher draw");

        self.dirty_ui = false;
        let x = rect_width / 3.0;
        let y = rect_height / 4.0;

        

        match self.mode {
            LauncherMode::Search => self.search.draw(config, cr, rect_width, rect_height, x, y),
            LauncherMode::Calculator => self.calculator.draw(config, cr, rect_width, rect_height, x, y),
            LauncherMode::Dashboard => self.dashboard.draw(config, cr, rect_width, rect_height, x, y)
        };
        self.extra_module.draw(config, cr, rect_width, rect_height, x, y);
        if !self.ratatoskr_connected {
            cr_color(cr, get_color_gradient(1.0));
            let _ = cr_text_aligned_pango(cr, "󱧌".into(), 24.0, 50.0, 50.0, 0.0, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LauncherMode, mode_for_first_char, mode_for_query};

    #[test]
    fn first_character_selects_mode_without_calculator_history() {
        assert_eq!(mode_for_first_char('7', false, LauncherMode::Search), LauncherMode::Calculator);
        assert_eq!(mode_for_first_char('a', false, LauncherMode::Calculator), LauncherMode::Search);
        assert_eq!(mode_for_first_char('(', false, LauncherMode::Search), LauncherMode::Calculator);
        assert_eq!(mode_for_first_char('[', false, LauncherMode::Search), LauncherMode::Calculator);
    }

    #[test]
    fn calculator_history_keeps_calculator_selected() {
        assert_eq!(mode_for_first_char('a', true, LauncherMode::Search), LauncherMode::Calculator);
    }

    #[test]
    fn unclassified_characters_keep_the_input_handler_default() {
        assert_eq!(mode_for_first_char('?', false, LauncherMode::Search), LauncherMode::Search);
        assert_eq!(mode_for_first_char('?', false, LauncherMode::Calculator), LauncherMode::Calculator);
    }

    #[test]
    fn query_switches_between_search_and_dashboard_but_preserves_calculator() {
        assert_eq!(mode_for_query("rat", LauncherMode::Search), LauncherMode::Dashboard);
        assert_eq!(mode_for_query("rat metrics", LauncherMode::Dashboard), LauncherMode::Dashboard);
        assert_eq!(mode_for_query("ra", LauncherMode::Dashboard), LauncherMode::Search);
        assert_eq!(mode_for_query("rat", LauncherMode::Calculator), LauncherMode::Calculator);
    }
}
