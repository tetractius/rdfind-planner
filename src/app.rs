use eframe::egui;
use egui::text::LayoutJob;
use std::collections::HashSet;
use web_time::Instant;

use crate::rdfind_parser::{DuplicateGroup, RdfindData};
use crate::script_generator::generate_removal_script;

// WASM-specific clipboard function using inline JavaScript
// This avoids the async clipboard API issues that cause "closure invoked recursively" errors
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function copy_to_clipboard_js(text) {
    try {
        const textarea = document.createElement('textarea');
        textarea.value = text;
        textarea.style.cssText = 'position:fixed;left:-9999px;top:-9999px;opacity:0;pointer-events:none;';
        document.body.appendChild(textarea);
        textarea.focus();
        textarea.select();
        const success = document.execCommand('copy');
        document.body.removeChild(textarea);
        return success;
    } catch (e) {
        console.warn('Copy to clipboard failed:', e);
        return false;
    }
}
"#)]
#[cfg(target_arch = "wasm32")]
extern "C" {
    fn copy_to_clipboard_js(text: &str) -> bool;
}

/// Simple Python syntax highlighter
struct PythonHighlighter;

impl PythonHighlighter {
    const KEYWORDS: &'static [&'static str] = &[
        "False", "None", "True", "and", "as", "assert", "async", "await",
        "break", "class", "continue", "def", "del", "elif", "else", "except",
        "finally", "for", "from", "global", "if", "import", "in", "is",
        "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try",
        "while", "with", "yield",
    ];
    
    const BUILTINS: &'static [&'static str] = &[
        "print", "len", "range", "str", "int", "float", "bool", "list", "dict",
        "set", "tuple", "open", "input", "format", "type", "isinstance", "hasattr",
        "getattr", "setattr", "enumerate", "zip", "map", "filter", "sorted",
        "reversed", "sum", "min", "max", "abs", "round", "any", "all",
    ];
    
    fn highlight(code: &str) -> LayoutJob {
        let mut job = LayoutJob::default();
        
        // Colors (dark theme friendly)
        let color_default = egui::Color32::from_rgb(220, 220, 220);
        let color_keyword = egui::Color32::from_rgb(198, 120, 221);  // Purple
        let color_string = egui::Color32::from_rgb(152, 195, 121);   // Green
        let color_comment = egui::Color32::from_rgb(128, 128, 128);  // Gray
        let color_number = egui::Color32::from_rgb(209, 154, 102);   // Orange
        let color_builtin = egui::Color32::from_rgb(97, 175, 239);   // Blue
        let color_decorator = egui::Color32::from_rgb(229, 192, 123); // Yellow
        let color_self = egui::Color32::from_rgb(224, 108, 117);     // Red
        
        let font_id = egui::FontId::monospace(13.0);
        
        let chars: Vec<char> = code.chars().collect();
        let mut i = 0;
        
        while i < chars.len() {
            let start = i;
            let c = chars[i];
            
            // Comment
            if c == '#' {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                job.append(&text, 0.0, egui::TextFormat::simple(font_id.clone(), color_comment));
                continue;
            }
            
            // String (single or double quote, including triple quotes)
            if c == '"' || c == '\'' {
                let quote = c;
                let mut is_triple = false;
                
                // Check for triple quote
                if i + 2 < chars.len() && chars[i + 1] == quote && chars[i + 2] == quote {
                    is_triple = true;
                    i += 3;
                } else {
                    i += 1;
                }
                
                // Find end of string
                loop {
                    if i >= chars.len() {
                        break;
                    }
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 2; // Skip escaped char
                        continue;
                    }
                    if is_triple {
                        if i + 2 < chars.len() && chars[i] == quote && chars[i + 1] == quote && chars[i + 2] == quote {
                            i += 3;
                            break;
                        }
                    } else if chars[i] == quote {
                        i += 1;
                        break;
                    } else if chars[i] == '\n' && !is_triple {
                        break; // Unterminated string
                    }
                    i += 1;
                }
                
                let text: String = chars[start..i].iter().collect();
                job.append(&text, 0.0, egui::TextFormat::simple(font_id.clone(), color_string));
                continue;
            }
            
            // Decorator
            if c == '@' && (start == 0 || chars[start - 1] == '\n' || chars[start - 1].is_whitespace()) {
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '@' || chars[i] == '.') {
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                job.append(&text, 0.0, egui::TextFormat::simple(font_id.clone(), color_decorator));
                continue;
            }
            
            // Number
            if c.is_ascii_digit() || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()) {
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == 'e' || chars[i] == 'E' || chars[i] == '_' || chars[i] == 'x' || chars[i] == 'X' || (chars[i] >= 'a' && chars[i] <= 'f') || (chars[i] >= 'A' && chars[i] <= 'F')) {
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                job.append(&text, 0.0, egui::TextFormat::simple(font_id.clone(), color_number));
                continue;
            }
            
            // Identifier or keyword
            if c.is_alphabetic() || c == '_' {
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                
                let color = if Self::KEYWORDS.contains(&word.as_str()) {
                    color_keyword
                } else if Self::BUILTINS.contains(&word.as_str()) {
                    color_builtin
                } else if word == "self" || word == "cls" {
                    color_self
                } else {
                    color_default
                };
                
                job.append(&word, 0.0, egui::TextFormat::simple(font_id.clone(), color));
                continue;
            }
            
            // Default: single character
            i += 1;
            let text: String = chars[start..i].iter().collect();
            job.append(&text, 0.0, egui::TextFormat::simple(font_id.clone(), color_default));
        }
        
        job
    }
}

/// Toast notification for temporary messages
#[derive(Clone)]
struct Toast {
    message: String,
    is_error: bool,
    created_at: Instant,
}

impl Toast {
    fn new(message: String, is_error: bool) -> Self {
        Self {
            message,
            is_error,
            created_at: Instant::now(),
        }
    }
    
    fn is_expired(&self) -> bool {
        self.created_at.elapsed().as_secs_f32() > 2.5
    }
    
    fn opacity(&self) -> f32 {
        let elapsed = self.created_at.elapsed().as_secs_f32();
        if elapsed < 0.2 {
            elapsed / 0.2 // Fade in
        } else if elapsed > 2.0 {
            1.0 - (elapsed - 2.0) / 0.5 // Fade out
        } else {
            1.0
        }
    }
}

/// Represents a navigable item in the list (for keyboard navigation)
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SelectableItem {
    pub group_id: usize,
    /// None = group header, Some(0) = original/first file, Some(1+) = duplicates
    pub file_index: Option<usize>,
}

impl SelectableItem {
    fn is_group_header(&self) -> bool {
        self.file_index.is_none()
    }
}

/// Main application state
pub struct RdfindPlannerApp {
    /// Parsed rdfind data
    rdfind_data: Option<RdfindData>,
    
    /// Set of file paths selected for removal
    selected_for_removal: HashSet<String>,
    
    /// Error message to display
    error_message: Option<String>,
    
    /// Success message to display
    success_message: Option<String>,
    
    /// Search/filter text
    search_filter: String,
    
    /// Expanded groups in the tree view
    expanded_groups: HashSet<usize>,
    
    /// Whether to show only groups with selections
    show_selected_only: bool,
    
    /// Generated script content (for preview/download)
    generated_script: Option<String>,
    
    /// Show script preview modal
    show_script_preview: bool,
    
    /// Raw file content for manual paste
    raw_input: String,
    
    /// Show raw input modal
    show_raw_input: bool,
    
    /// Toast notifications
    toasts: Vec<Toast>,
    
    /// Current focused item for keyboard navigation
    focused_item: Option<SelectableItem>,
    
    /// Anchor item for range selection (Shift held)
    range_anchor: Option<SelectableItem>,
    
    /// All visible items in order (for keyboard navigation) - cached
    visible_items: Vec<SelectableItem>,
    
    /// Track if tree panel has focus
    tree_has_focus: bool,
    
    /// Flag to scroll to focused item (set when keyboard navigation occurs)
    scroll_to_focused: bool,
    
    /// Current session ID (if loaded from URL)
    #[cfg(target_arch = "wasm32")]
    session_id: Option<String>,
    
    /// Pending session data loaded from API
    #[cfg(target_arch = "wasm32")]
    pending_session_data: std::sync::Arc<std::sync::Mutex<Option<Result<RdfindData, String>>>>,
    
    /// Whether we're currently loading a session
    #[cfg(target_arch = "wasm32")]
    loading_session: bool,
}

impl Default for RdfindPlannerApp {
    fn default() -> Self {
        Self {
            rdfind_data: None,
            selected_for_removal: HashSet::new(),
            error_message: None,
            success_message: None,
            search_filter: String::new(),
            expanded_groups: HashSet::new(),
            show_selected_only: false,
            generated_script: None,
            show_script_preview: false,
            raw_input: String::new(),
            show_raw_input: false,
            toasts: Vec::new(),
            focused_item: None,
            range_anchor: None,
            visible_items: Vec::new(),
            tree_has_focus: false,
            scroll_to_focused: false,
            #[cfg(target_arch = "wasm32")]
            session_id: None,
            #[cfg(target_arch = "wasm32")]
            pending_session_data: std::sync::Arc::new(std::sync::Mutex::new(None)),
            #[cfg(target_arch = "wasm32")]
            loading_session: false,
        }
    }
}

impl RdfindPlannerApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        #[allow(unused_mut)]
        let mut app = Self::default();
        
        // Check for session parameter in URL (WASM only)
        #[cfg(target_arch = "wasm32")]
        {
            app.check_url_session();
        }
        
        app
    }
    
    /// Check URL for session parameter and start loading if present
    #[cfg(target_arch = "wasm32")]
    fn check_url_session(&mut self) {
        if let Some(session_id) = Self::get_session_from_url() {
            self.session_id = Some(session_id.clone());
            self.loading_session = true;
            self.success_message = Some(format!("Loading session {}...", &session_id[..8.min(session_id.len())]));
            
            // Start async fetch
            let pending_data = self.pending_session_data.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let result = Self::fetch_session_data(&session_id).await;
                if let Ok(mut guard) = pending_data.lock() {
                    *guard = Some(result);
                }
            });
        }
    }
    
    /// Get session ID from URL query parameter
    #[cfg(target_arch = "wasm32")]
    fn get_session_from_url() -> Option<String> {
        let window = web_sys::window()?;
        let location = window.location();
        let search = location.search().ok()?;
        
        if search.is_empty() {
            return None;
        }
        
        let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
        params.get("session")
    }
    
    /// Fetch session data from API
    #[cfg(target_arch = "wasm32")]
    async fn fetch_session_data(session_id: &str) -> Result<RdfindData, String> {
        use wasm_bindgen::JsCast;
        use wasm_bindgen_futures::JsFuture;
        
        let window = web_sys::window().ok_or("No window")?;
        
        let url = format!("/api/session/{}", session_id);
        
        let resp_value = JsFuture::from(window.fetch_with_str(&url))
            .await
            .map_err(|e| format!("Fetch failed: {:?}", e))?;
        
        let resp: web_sys::Response = resp_value.dyn_into()
            .map_err(|_| "Response conversion failed")?;
        
        if !resp.ok() {
            return Err(format!("Session not found (status {})", resp.status()));
        }
        
        let json = JsFuture::from(resp.json().map_err(|_| "Failed to get JSON")?)
            .await
            .map_err(|e| format!("JSON parse failed: {:?}", e))?;
        
        // Parse the response
        let data_str = js_sys::JSON::stringify(&json)
            .map_err(|_| "Failed to stringify JSON")?
            .as_string()
            .ok_or("Failed to convert to string")?;
        
        #[derive(serde::Deserialize)]
        struct SessionResponse {
            data: RdfindData,
        }
        
        let response: SessionResponse = serde_json::from_str(&data_str)
            .map_err(|e| format!("Failed to parse response: {}", e))?;
        
        Ok(response.data)
    }
    
    /// Check for pending session data (called in update loop)
    #[cfg(target_arch = "wasm32")]
    fn check_pending_session(&mut self) {
        if !self.loading_session {
            return;
        }
        
        let result = {
            let mut guard = self.pending_session_data.lock().ok();
            guard.as_mut().and_then(|g| g.take())
        };
        
        if let Some(result) = result {
            self.loading_session = false;
            match result {
                Ok(data) => {
                    let groups = data.groups.len();
                    self.rdfind_data = Some(data);
                    self.selected_for_removal.clear();
                    self.expanded_groups.clear();
                    self.error_message = None;
                    self.success_message = Some(format!(
                        "Session loaded! {} duplicate groups found.",
                        groups
                    ));
                }
                Err(e) => {
                    self.error_message = Some(format!("Failed to load session: {}", e));
                    self.success_message = None;
                }
            }
        }
    }
    
    fn show_toast(&mut self, message: String, is_error: bool) {
        self.toasts.push(Toast::new(message, is_error));
    }
    
    /// Get all file paths in a group
    fn get_group_files(&self, group: &DuplicateGroup) -> Vec<String> {
        let mut files = vec![group.original.path.clone()];
        files.extend(group.duplicates.iter().map(|d| d.path.clone()));
        files
    }
    
    /// Count how many files from a group are selected for removal
    fn count_selected_in_group(&self, group: &DuplicateGroup) -> usize {
        let files = self.get_group_files(group);
        files.iter().filter(|f| self.selected_for_removal.contains(*f)).count()
    }
    
    /// Check if we can select another file from this group
    fn can_select_more_in_group(&self, group: &DuplicateGroup) -> bool {
        let total_files = 1 + group.duplicates.len(); // original + duplicates
        let selected = self.count_selected_in_group(group);
        selected < total_files - 1 // Must keep at least one file
    }
    
    /// Toggle file selection with constraint checking
    fn toggle_file_selection(&mut self, group: &DuplicateGroup, path: &str) -> bool {
        if self.selected_for_removal.contains(path) {
            // Always allow deselection
            self.selected_for_removal.remove(path);
            true
        } else {
            // Check constraint before selection
            if self.can_select_more_in_group(group) {
                self.selected_for_removal.insert(path.to_string());
                true
            } else {
                self.show_toast(
                    "Cannot remove all copies! At least one must remain.".to_string(),
                    true
                );
                false
            }
        }
    }
    
    /// Get file path for a selectable item (returns None for group headers)
    fn get_item_path(&self, item: &SelectableItem) -> Option<String> {
        let file_idx = item.file_index?; // Return None for group headers
        
        if let Some(ref data) = self.rdfind_data {
            if let Some(group) = data.groups.iter().find(|g| g.id == item.group_id) {
                if file_idx == 0 {
                    return Some(group.original.path.clone());
                } else if file_idx <= group.duplicates.len() {
                    return Some(group.duplicates[file_idx - 1].path.clone());
                }
            }
        }
        None
    }
    
    /// Get group for an item
    fn get_item_group(&self, item: &SelectableItem) -> Option<DuplicateGroup> {
        if let Some(ref data) = self.rdfind_data {
            return data.groups.iter().find(|g| g.id == item.group_id).cloned();
        }
        None
    }
    
    /// Build the list of visible items based on current filters and expanded groups
    fn build_visible_items(&mut self) {
        self.visible_items.clear();
        
        if let Some(ref data) = self.rdfind_data {
            let search_lower = self.search_filter.to_lowercase();
            
            for group in &data.groups {
                // Filter logic
                let matches_filter = search_lower.is_empty() || 
                    group.original.path.to_lowercase().contains(&search_lower) ||
                    group.duplicates.iter().any(|d| d.path.to_lowercase().contains(&search_lower));
                
                let has_selection = self.count_selected_in_group(group) > 0;
                
                if !matches_filter {
                    continue;
                }
                
                if self.show_selected_only && !has_selection {
                    continue;
                }
                
                // Always add group header (for keyboard navigation)
                self.visible_items.push(SelectableItem {
                    group_id: group.id,
                    file_index: None, // None = group header
                });
                
                // Add file items only if group is expanded
                if self.expanded_groups.contains(&group.id) {
                    // Add original/first file
                    self.visible_items.push(SelectableItem {
                        group_id: group.id,
                        file_index: Some(0),
                    });
                    
                    // Add duplicates
                    for idx in 0..group.duplicates.len() {
                        self.visible_items.push(SelectableItem {
                            group_id: group.id,
                            file_index: Some(idx + 1),
                        });
                    }
                }
            }
        }
    }
    
    /// Handle keyboard navigation
    fn handle_keyboard_input(&mut self, ctx: &egui::Context) {
        if self.rdfind_data.is_none() || !self.tree_has_focus {
            return;
        }
        
        let modifiers = ctx.input(|i| i.modifiers);
        
        ctx.input(|i| {
            // Arrow key navigation (up/down)
            if i.key_pressed(egui::Key::ArrowDown) {
                self.move_focus(1);
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                self.move_focus(-1);
            }
            
            // Left arrow: collapse group (or move to group header)
            if i.key_pressed(egui::Key::ArrowLeft) {
                if let Some(ref item) = self.focused_item.clone() {
                    if item.is_group_header() {
                        // Already on header, collapse if expanded
                        if self.expanded_groups.contains(&item.group_id) {
                            self.expanded_groups.remove(&item.group_id);
                            self.build_visible_items();
                        }
                    } else {
                        // On a file, move to its group header
                        self.focused_item = Some(SelectableItem {
                            group_id: item.group_id,
                            file_index: None,
                        });
                        self.scroll_to_focused = true;
                    }
                }
            }
            
            // Right arrow: expand group (or move to first file)
            if i.key_pressed(egui::Key::ArrowRight) {
                if let Some(ref item) = self.focused_item.clone() {
                    if item.is_group_header() {
                        if !self.expanded_groups.contains(&item.group_id) {
                            // Expand the group
                            self.expanded_groups.insert(item.group_id);
                            self.build_visible_items();
                        }
                        // Move to first file in group
                        self.focused_item = Some(SelectableItem {
                            group_id: item.group_id,
                            file_index: Some(0),
                        });
                        self.scroll_to_focused = true;
                    }
                    // If already on a file, do nothing (or could move to next group)
                }
            }
            
            // Space to toggle selection (only for files, not headers)
            if i.key_pressed(egui::Key::Space) {
                if let Some(item) = self.focused_item.clone() {
                    if item.is_group_header() {
                        // Toggle expand/collapse for group header
                        if self.expanded_groups.contains(&item.group_id) {
                            self.expanded_groups.remove(&item.group_id);
                        } else {
                            self.expanded_groups.insert(item.group_id);
                        }
                        self.build_visible_items();
                    } else if let (Some(path), Some(group)) = (self.get_item_path(&item), self.get_item_group(&item)) {
                        self.toggle_file_selection(&group, &path);
                    }
                }
            }
            
            // Enter to expand/collapse group
            if i.key_pressed(egui::Key::Enter) {
                if let Some(ref item) = self.focused_item {
                    if self.expanded_groups.contains(&item.group_id) {
                        self.expanded_groups.remove(&item.group_id);
                    } else {
                        self.expanded_groups.insert(item.group_id);
                    }
                    // Rebuild visible items after expand/collapse
                    self.build_visible_items();
                }
            }
            
            // Cmd/Ctrl + A to select all
            if i.key_pressed(egui::Key::A) && modifiers.command {
                self.select_all_duplicates();
            }
        });
    }
    
    fn select_all_duplicates(&mut self) {
        if let Some(ref data) = self.rdfind_data {
            for group in &data.groups {
                let total = 1 + group.duplicates.len();
                let max_selectable = total - 1;
                let mut selected_count = 0;
                
                for dup in &group.duplicates {
                    if selected_count < max_selectable {
                        self.selected_for_removal.insert(dup.path.clone());
                        selected_count += 1;
                    }
                }
            }
        }
    }

    fn move_focus(&mut self, direction: i32) {
        if self.visible_items.is_empty() {
            // If no items visible, try to expand first group and rebuild
            if let Some(ref data) = self.rdfind_data {
                if let Some(first_group) = data.groups.first() {
                    self.expanded_groups.insert(first_group.id);
                    self.build_visible_items();
                }
            }
            if self.visible_items.is_empty() {
                return;
            }
        }
        
        let current_idx = if let Some(ref focused) = self.focused_item {
            self.visible_items.iter().position(|i| i == focused).unwrap_or(0)
        } else {
            if direction > 0 { 0 } else { self.visible_items.len().saturating_sub(1) }
        };
        
        let new_idx = if direction > 0 {
            (current_idx + 1).min(self.visible_items.len().saturating_sub(1))
        } else {
            current_idx.saturating_sub(1)
        };
        
        if new_idx < self.visible_items.len() {
            self.focused_item = Some(self.visible_items[new_idx].clone());
            self.scroll_to_focused = true;
        }
    }

    fn parse_content(&mut self, content: &str) {
        match RdfindData::parse(content) {
            Ok(data) => {
                self.rdfind_data = Some(data);
                self.selected_for_removal.clear();
                self.expanded_groups.clear();
                self.focused_item = None;
                self.range_anchor = None;
                self.visible_items.clear();
                self.error_message = None;
                self.success_message = Some("Successfully loaded rdfind data!".to_string());
            }
            Err(e) => {
                self.error_message = Some(e);
                self.success_message = None;
            }
        }
    }

    fn render_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("🔍 Rdfind Duplicate Planner");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.hyperlink_to("GitHub", "https://github.com");
                ui.label("|");
                ui.label(format!("v{}", env!("CARGO_PKG_VERSION")));
            });
        });
        ui.add_space(8.0);
        ui.separator();
    }

    fn render_file_input(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        
        ui.horizontal(|ui| {
            ui.heading("📁 Load rdfind Output");
        });
        
        ui.add_space(5.0);
        
        ui.horizontal(|ui| {
            #[cfg(not(target_arch = "wasm32"))]
            {
                if ui.button("📂 Open File...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Text files", &["txt", "log"])
                        .add_filter("All files", &["*"])
                        .pick_file()
                    {
                        match std::fs::read_to_string(&path) {
                            Ok(content) => self.parse_content(&content),
                            Err(e) => {
                                self.error_message = Some(format!("Failed to read file: {}", e));
                            }
                        }
                    }
                }
            }
            
            #[cfg(target_arch = "wasm32")]
            {
                ui.label("📂 Drag & drop a file or use paste below");
            }
            
            if ui.button("📝 Paste Content").clicked() {
                self.show_raw_input = true;
            }
            
            if ui.button("📋 Load Sample").clicked() {
                self.load_sample_data();
            }
        });
        
        // Show error or success messages
        if let Some(ref error) = self.error_message {
            ui.add_space(5.0);
            ui.colored_label(egui::Color32::RED, format!("❌ {}", error));
        }
        
        if let Some(ref success) = self.success_message {
            ui.add_space(5.0);
            ui.colored_label(egui::Color32::GREEN, format!("✓ {}", success));
        }
        
        // Tip for generating rdfind output
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("💡 Tip: Run");
            ui.code("rdfind -outputname results.txt /path/to/scan");
            ui.label("to generate the input file.");
        });
    }

    fn load_sample_data(&mut self) {
        let sample = r#"# Automatically generated
# duptype id depth size device inode priority name
DUPTYPE_FIRST_OCCURRENCE 1 1 1048576 66306 123456 1 /home/user/documents/report.pdf
DUPTYPE_WITHIN_SAME_TREE -1 1 1048576 66306 123457 1 /home/user/backup/documents/report.pdf
DUPTYPE_WITHIN_SAME_TREE -1 2 1048576 66306 123458 1 /home/user/old_backup/report.pdf
DUPTYPE_FIRST_OCCURRENCE 2 1 524288 66306 223456 1 /home/user/photos/vacation.jpg
DUPTYPE_WITHIN_SAME_TREE -1 1 524288 66306 223457 1 /home/user/photos/duplicates/vacation.jpg
DUPTYPE_WITHIN_SAME_TREE -1 1 524288 66306 223458 1 /home/user/photos/to_sort/vacation.jpg
DUPTYPE_WITHIN_SAME_TREE -1 2 524288 66306 223459 1 /home/user/backup/photos/vacation.jpg
DUPTYPE_FIRST_OCCURRENCE 3 1 2097152 66306 323456 1 /home/user/videos/clip.mp4
DUPTYPE_WITHIN_SAME_TREE -1 1 2097152 66306 323457 1 /home/user/videos/archive/clip.mp4
DUPTYPE_FIRST_OCCURRENCE 4 1 4096 66306 423456 1 /home/user/scripts/backup.sh
DUPTYPE_WITHIN_SAME_TREE -1 1 4096 66306 423457 1 /home/user/bin/backup.sh
DUPTYPE_FIRST_OCCURRENCE 5 1 8192 66306 523456 1 /home/user/config/settings.json
DUPTYPE_WITHIN_SAME_TREE -1 1 8192 66306 523457 1 /home/user/backup/config/settings.json
"#;
        self.parse_content(sample);
    }

    fn render_statistics(&self, ui: &mut egui::Ui) {
        if let Some(ref data) = self.rdfind_data {
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(5.0);
            
            ui.horizontal(|ui| {
                ui.heading("📊 Statistics");
            });
            
            ui.add_space(5.0);
            
            egui::Grid::new("stats_grid")
                .num_columns(4)
                .spacing([40.0, 4.0])
                .show(ui, |ui| {
                    ui.label("📁 Total Files:");
                    ui.strong(data.total_files.to_string());
                    ui.label("🔗 Duplicate Groups:");
                    ui.strong(data.groups.len().to_string());
                    ui.end_row();
                    
                    ui.label("📋 Total Duplicates:");
                    ui.strong(data.total_duplicates.to_string());
                    ui.label("💾 Wasted Space:");
                    ui.strong(RdfindData::format_size(data.total_wasted_space));
                    ui.end_row();
                    
                    let selected_count = self.selected_for_removal.len();
                    let selected_size: u64 = data.groups.iter()
                        .flat_map(|g| {
                            let mut files = vec![&g.original];
                            files.extend(g.duplicates.iter());
                            files
                        })
                        .filter(|f| self.selected_for_removal.contains(&f.path))
                        .map(|f| f.size)
                        .sum();
                    
                    ui.label("✓ Selected for Removal:");
                    ui.strong(format!("{} files", selected_count));
                    ui.label("🗑️ Space to Free:");
                    ui.colored_label(
                        egui::Color32::from_rgb(50, 200, 50),
                        RdfindData::format_size(selected_size)
                    );
                    ui.end_row();
                });
        }
    }

    fn render_keyboard_legend(&self, ui: &mut egui::Ui) {
        if self.rdfind_data.is_none() {
            return;
        }
        
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(5.0);
        
        // Collapsible keyboard shortcuts section (collapsed by default)
        ui.horizontal(|ui| {
            egui::CollapsingHeader::new(
                egui::RichText::new("⌨ Keyboard Shortcuts").heading()
            )
            .default_open(false)
            .show(ui, |ui| {
                let modifier_key = if cfg!(target_os = "macos") { "⌘ Cmd" } else { "Ctrl" };
            
            egui::Grid::new("keyboard_legend")
                .num_columns(2)
                .spacing([20.0, 2.0])
                .show(ui, |ui| {
                    ui.code("↑ / ↓");
                    ui.label("Navigate between groups and files");
                    ui.end_row();
                    
                    ui.code("← / →");
                    ui.label("Collapse/expand group, or move to group header");
                    ui.end_row();
                    
                    ui.code("Space");
                    ui.label("Toggle selection (file) or expand/collapse (group)");
                    ui.end_row();
                    
                    ui.code("Enter");
                    ui.label("Expand/collapse focused group");
                    ui.end_row();
                    
                    ui.code(format!("{} + Click", modifier_key));
                    ui.label("Toggle individual item without affecting others");
                    ui.end_row();
                    
                    ui.code("Shift + Click");
                    ui.label("Range select from last clicked to current");
                    ui.end_row();
                    
                    ui.code(format!("{} + A", modifier_key));
                    ui.label("Select all duplicates (keeps one per group)");
                    ui.end_row();
                });
            
                ui.add_space(5.0);
                ui.label(
                    egui::RichText::new("Note: At least one copy must remain in each group")
                        .italics()
                        .color(egui::Color32::from_rgb(150, 150, 150))
                );
            });
            
            // Hint text next to the header
            ui.label(
                egui::RichText::new("(click on file list first to focus)")
                    .italics()
                    .small()
                    .color(egui::Color32::from_rgb(150, 150, 150))
            );
        });
    }

    fn render_toolbar(&mut self, ui: &mut egui::Ui) {
        if self.rdfind_data.is_none() {
            return;
        }
        
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(5.0);
        
        ui.horizontal(|ui| {
            ui.heading("🛠️ Actions");
        });
        
        ui.add_space(5.0);
        
        ui.horizontal(|ui| {
            // Search filter
            ui.label("🔎");
            let filter_response = ui.add(
                egui::TextEdit::singleline(&mut self.search_filter)
                    .hint_text("Filter files...")
                    .desired_width(200.0)
            );
            
            if filter_response.changed() {
                self.build_visible_items();
            }
            
            if ui.button("✕").clicked() {
                self.search_filter.clear();
                self.build_visible_items();
            }
            
            ui.separator();
            
            // Selection actions - now respects the N-1 constraint
            if ui.button("☑ Select All Duplicates").clicked() {
                self.select_all_duplicates();
            }
            
            if ui.button("☐ Clear Selection").clicked() {
                self.selected_for_removal.clear();
            }
            
            ui.separator();
            
            // View options
            if ui.checkbox(&mut self.show_selected_only, "Show selected only").changed() {
                self.build_visible_items();
            }
            
            ui.separator();
            
            // Expand/Collapse all
            if ui.button("⊞ Expand All").clicked() {
                if let Some(ref data) = self.rdfind_data {
                    for group in &data.groups {
                        self.expanded_groups.insert(group.id);
                    }
                }
                self.build_visible_items();
            }
            
            if ui.button("⊟ Collapse All").clicked() {
                self.expanded_groups.clear();
                self.build_visible_items();
            }
        });
    }

    fn render_file_tree(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.rdfind_data.is_none() {
            return;
        }
        
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(5.0);
        
        ui.horizontal(|ui| {
            ui.heading("📂 Duplicate Groups");
            if self.tree_has_focus {
                ui.label(
                    egui::RichText::new("(keyboard active)")
                        .color(egui::Color32::from_rgb(100, 200, 100))
                        .small()
                );
            } else {
                ui.label(
                    egui::RichText::new("(click to activate keyboard)")
                        .color(egui::Color32::from_rgb(150, 150, 150))
                        .small()
                );
            }
        });
        
        ui.add_space(5.0);
        
        let data = self.rdfind_data.as_ref().unwrap().clone();
        let search_lower = self.search_filter.to_lowercase();
        let modifiers = ctx.input(|i| i.modifiers);
        
        // Create a frame for the tree area that can receive focus
        // Minimum height ensures scrollbar is always visible (approx 16 lines)
        let tree_response = egui::Frame::none()
            .fill(egui::Color32::from_rgba_unmultiplied(30, 30, 40, 100))
            .rounding(4.0)
            .inner_margin(8.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .min_scrolled_height(320.0)
                    .max_height(400.0)
                    .show(ui, |ui| {
                        // Set minimum content height to ensure scrollbar appears
                        ui.set_min_height(300.0);
                        for group in &data.groups {
                            // Filter logic
                            let matches_filter = search_lower.is_empty() || 
                                group.original.path.to_lowercase().contains(&search_lower) ||
                                group.duplicates.iter().any(|d| d.path.to_lowercase().contains(&search_lower));
                            
                            let has_selection = self.count_selected_in_group(group) > 0;
                            
                            if !matches_filter {
                                continue;
                            }
                            
                            if self.show_selected_only && !has_selection {
                                continue;
                            }
                            
                            self.render_group(ui, group, modifiers);
                        }
                    });
            });
        
        // Check if tree area was clicked to give it focus
        let tree_rect = tree_response.response.rect;
        if ui.input(|i| i.pointer.any_click()) {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if tree_rect.contains(pos) {
                    self.tree_has_focus = true;
                } else {
                    self.tree_has_focus = false;
                }
            }
        }
    }

    fn render_group(&mut self, ui: &mut egui::Ui, group: &DuplicateGroup, modifiers: egui::Modifiers) {
        let is_expanded = self.expanded_groups.contains(&group.id);
        let selected_count = self.count_selected_in_group(group);
        let total_files = 1 + group.duplicates.len();
        
        // Check if this group header is focused
        let header_item = SelectableItem {
            group_id: group.id,
            file_index: None,
        };
        let is_header_focused = self.focused_item.as_ref() == Some(&header_item);
        
        // Group header
        let header_color = if selected_count > 0 {
            egui::Color32::from_rgb(100, 180, 100)
        } else {
            ui.style().visuals.text_color()
        };
        
        // Draw header with focus highlight
        let header_response = ui.horizontal(|ui| {
            // Background for focused header
            if is_header_focused {
                let rect = ui.available_rect_before_wrap();
                ui.painter().rect_filled(
                    rect,
                    2.0,
                    egui::Color32::from_rgba_unmultiplied(100, 150, 255, 60)
                );
            }
            
            // Expand/collapse button
            let icon = if is_expanded { "▼" } else { "▶" };
            if ui.button(icon).clicked() {
                if is_expanded {
                    self.expanded_groups.remove(&group.id);
                } else {
                    self.expanded_groups.insert(group.id);
                }
                self.build_visible_items();
                self.focused_item = Some(header_item.clone());
                self.tree_has_focus = true;
            }
            
            // Group info (make it clickable)
            let label_response = ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "Group #{} • {} • {} file{} {}",
                        group.id,
                        RdfindData::format_size(group.size),
                        total_files,
                        if total_files == 1 { "" } else { "s" },
                        if selected_count > 0 { 
                            format!("({}/{} to remove)", selected_count, total_files - 1) 
                        } else { 
                            String::new() 
                        }
                    ))
                    .color(header_color)
                )
                .sense(egui::Sense::click())
            );
            
            if label_response.clicked() {
                self.focused_item = Some(header_item.clone());
                self.tree_has_focus = true;
                // Toggle expand on click
                if is_expanded {
                    self.expanded_groups.remove(&group.id);
                } else {
                    self.expanded_groups.insert(group.id);
                }
                self.build_visible_items();
            }
            
            // Quick actions
            if ui.small_button("Select all dups").clicked() {
                let max_selectable = total_files - 1;
                let mut selected = self.count_selected_in_group(group);
                
                // Select duplicates (not original) up to limit
                for dup in &group.duplicates {
                    if selected < max_selectable && !self.selected_for_removal.contains(&dup.path) {
                        self.selected_for_removal.insert(dup.path.clone());
                        selected += 1;
                    }
                }
            }
        });
        
        // Clicking anywhere on header row focuses it
        if header_response.response.interact(egui::Sense::click()).clicked() {
            self.focused_item = Some(header_item);
            self.tree_has_focus = true;
        }
        
        // Scroll to focused header if needed (only scrolls if out of view)
        if is_header_focused && self.scroll_to_focused {
            header_response.response.scroll_to_me(None);
        }
        
        // Expanded content - show ALL files (original and duplicates)
        if is_expanded {
            ui.indent(format!("group_{}", group.id), |ui| {
                // Original file
                self.render_file_row(ui, group, &group.original.path.clone(), true, 0, modifiers);
                
                // Duplicates
                for (idx, dup) in group.duplicates.iter().enumerate() {
                    self.render_file_row(ui, group, &dup.path.clone(), false, idx + 1, modifiers);
                }
            });
        }
        
        ui.add_space(4.0);
    }

    fn render_file_row(
        &mut self, 
        ui: &mut egui::Ui, 
        group: &DuplicateGroup, 
        path: &str, 
        is_original: bool,
        file_index: usize,
        modifiers: egui::Modifiers,
    ) {
        let item = SelectableItem {
            group_id: group.id,
            file_index: Some(file_index),
        };
        
        let is_focused = self.focused_item.as_ref() == Some(&item);
        let is_selected = self.selected_for_removal.contains(path);
        let can_select = self.can_select_more_in_group(group) || is_selected;
        
        // Create the row with interaction
        let row_response = ui.horizontal(|ui| {
            // Background for focused item
            if is_focused {
                let rect = ui.available_rect_before_wrap();
                ui.painter().rect_filled(
                    rect,
                    2.0,
                    egui::Color32::from_rgba_unmultiplied(100, 150, 255, 60)
                );
            }
            
            // Checkbox
            let mut selected = is_selected;
            let checkbox_response = ui.add_enabled(can_select, egui::Checkbox::without_text(&mut selected));
            
            if checkbox_response.clicked() {
                self.handle_item_click(&item, group, path, modifiers);
            }
            
            // Icon
            let icon = if is_original { "📄" } else { "📋" };
            ui.label(icon);
            
            // First file indicator
            if is_original {
                ui.colored_label(egui::Color32::from_rgb(100, 150, 255), "[FIRST]");
            }
            
            // Path with appropriate color
            let text_color = if is_selected {
                egui::Color32::from_rgb(255, 100, 100)
            } else if !can_select {
                egui::Color32::from_rgb(100, 100, 100)
            } else {
                ui.style().visuals.text_color()
            };
            
            // Make the path clickable
            let path_response = ui.add(
                egui::Label::new(egui::RichText::new(path).color(text_color))
                    .sense(egui::Sense::click())
            );
            
            if path_response.clicked() {
                self.handle_item_click(&item, group, path, modifiers);
            }
        });
        
        // Row click handling
        if row_response.response.interact(egui::Sense::click()).clicked() {
            self.focused_item = Some(item.clone());
            self.tree_has_focus = true;
        }
        
        // Scroll to focused row if needed (only scrolls if out of view)
        if is_focused && self.scroll_to_focused {
            row_response.response.scroll_to_me(None);
        }
    }
    
    fn handle_item_click(
        &mut self,
        item: &SelectableItem,
        group: &DuplicateGroup,
        path: &str,
        modifiers: egui::Modifiers,
    ) {
        self.focused_item = Some(item.clone());
        self.tree_has_focus = true;
        
        if modifiers.shift {
            // Range selection
            if let Some(anchor) = self.range_anchor.clone() {
                self.select_range(&anchor, item);
            } else {
                self.toggle_file_selection(group, path);
            }
        } else {
            // Normal or Cmd/Ctrl click - both just toggle the item
            self.toggle_file_selection(group, path);
        }
        
        // Update range anchor
        self.range_anchor = Some(item.clone());
    }

    fn select_range(&mut self, from: &SelectableItem, to: &SelectableItem) {
        // Find positions in visible_items
        let from_pos = self.visible_items.iter().position(|i| i == from);
        let to_pos = self.visible_items.iter().position(|i| i == to);
        
        if let (Some(start), Some(end)) = (from_pos, to_pos) {
            let (start, end) = if start <= end { (start, end) } else { (end, start) };
            
            for idx in start..=end {
                if let Some(item) = self.visible_items.get(idx).cloned() {
                    if let Some(path) = self.get_item_path(&item) {
                        if let Some(group) = self.get_item_group(&item) {
                            if self.can_select_more_in_group(&group) && !self.selected_for_removal.contains(&path) {
                                self.selected_for_removal.insert(path);
                            }
                        }
                    }
                }
            }
        }
    }

    fn render_script_generation(&mut self, ui: &mut egui::Ui) {
        if self.rdfind_data.is_none() || self.selected_for_removal.is_empty() {
            return;
        }
        
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(5.0);
        
        ui.horizontal(|ui| {
            ui.heading("📜 Generate Removal Script");
        });
        
        ui.add_space(5.0);
        
        ui.horizontal(|ui| {
            if ui.button("🔍 Preview Script").clicked() {
                self.generate_script(false);
                self.show_script_preview = true;
            }
            
            if ui.button("⬇️ Download Script").clicked() {
                self.generate_script(false);
                self.download_script();
            }
            
            if ui.button("⬇️ Download (Dry-Run Mode)").clicked() {
                self.generate_script(true);
                self.download_script();
            }
        });
        
        ui.add_space(5.0);
        ui.label(format!(
            "Will generate script to remove {} file(s)",
            self.selected_for_removal.len()
        ));
    }

    fn generate_script(&mut self, dry_run: bool) {
        if let Some(ref data) = self.rdfind_data {
            let selected: Vec<String> = self.selected_for_removal.iter().cloned().collect();
            self.generated_script = Some(generate_removal_script(data, &selected, dry_run));
        }
    }

    fn download_script(&self) {
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(ref script) = self.generated_script {
                self.download_file_wasm("remove_duplicates.py", script);
            }
        }
        
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(ref script) = self.generated_script {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("remove_duplicates.py")
                    .add_filter("Python files", &["py"])
                    .save_file()
                {
                    if let Err(e) = std::fs::write(&path, script) {
                        log::error!("Failed to save script: {}", e);
                    }
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn download_file_wasm(&self, filename: &str, content: &str) {
        use wasm_bindgen::JsCast;
        
        let window = web_sys::window().unwrap();
        let document = window.document().unwrap();
        
        // Create blob using simpler API
        let parts = js_sys::Array::new();
        parts.push(&wasm_bindgen::JsValue::from_str(content));
        
        let blob = web_sys::Blob::new_with_str_sequence(&parts).unwrap();
        
        // Create download URL
        let url = web_sys::Url::create_object_url_with_blob(&blob).unwrap();
        
        // Create and click download link
        let a: web_sys::HtmlAnchorElement = document
            .create_element("a")
            .unwrap()
            .dyn_into()
            .unwrap();
        
        a.set_href(&url);
        a.set_download(filename);
        a.click();
        
        // Cleanup
        let _ = web_sys::Url::revoke_object_url(&url);
    }
    
    #[cfg(target_arch = "wasm32")]
    fn copy_to_clipboard_wasm(&mut self, text: String) {
        // Use inline JavaScript to copy text - avoids WASM closure issues
        // with the async clipboard API
        let success = copy_to_clipboard_js(&text);
        if success {
            self.show_toast("Copied to clipboard!".to_string(), false);
        } else {
            self.show_toast("Copy failed - select text and use Ctrl+C".to_string(), true);
        }
    }

    fn render_script_preview_modal(&mut self, ctx: &egui::Context) {
        if !self.show_script_preview {
            return;
        }
        
        egui::Window::new("📜 Script Preview")
            .collapsible(false)
            .resizable(true)
            .default_width(900.0)
            .default_height(600.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("⬇️ Download").clicked() {
                        self.download_script();
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        if ui.button("📋 Copy to Clipboard").clicked() {
                            if let Some(script) = self.generated_script.clone() {
                                self.copy_to_clipboard_wasm(script);
                            }
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        if ui.button("📋 Copy to Clipboard").clicked() {
                            if let Some(ref script) = self.generated_script {
                                ui.output_mut(|o| o.copied_text = script.clone());
                                self.show_toast("Copied to clipboard!".to_string(), false);
                            }
                        }
                    }
                    if ui.button("✕ Close").clicked() {
                        self.show_script_preview = false;
                    }
                });
                
                ui.separator();
                
                // Dark background for code
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(30, 30, 35))
                    .inner_margin(egui::Margin::same(10.0))
                    .rounding(4.0)
                    .show(ui, |ui| {
                        egui::ScrollArea::both()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if let Some(ref script) = self.generated_script {
                                    // Add line numbers alongside highlighted code
                                    let lines: Vec<&str> = script.lines().collect();
                                    let line_count = lines.len();
                                    let line_num_width = format!("{}", line_count).len();
                                    
                                    ui.horizontal(|ui| {
                                        // Line numbers column
                                        ui.vertical(|ui| {
                                            for (i, _) in lines.iter().enumerate() {
                                                ui.label(
                                                    egui::RichText::new(format!("{:>width$}", i + 1, width = line_num_width))
                                                        .monospace()
                                                        .size(13.0)
                                                        .color(egui::Color32::from_rgb(100, 100, 100))
                                                );
                                            }
                                        });
                                        
                                        ui.add_space(10.0);
                                        
                                        // Separator line
                                        let rect = ui.available_rect_before_wrap();
                                        ui.painter().vline(
                                            rect.left(),
                                            rect.top()..=rect.bottom(),
                                            egui::Stroke::new(1.0, egui::Color32::from_rgb(60, 60, 70))
                                        );
                                        
                                        ui.add_space(10.0);
                                        
                                        // Highlighted code
                                        ui.vertical(|ui| {
                                            let job = PythonHighlighter::highlight(script);
                                            ui.label(job);
                                        });
                                    });
                                }
                            });
                    });
            });
    }

    fn render_raw_input_modal(&mut self, ctx: &egui::Context) {
        if !self.show_raw_input {
            return;
        }
        
        egui::Window::new("📝 Paste rdfind Output")
            .collapsible(false)
            .resizable(true)
            .default_width(700.0)
            .default_height(400.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("✓ Parse").clicked() {
                        self.parse_content(&self.raw_input.clone());
                        if self.error_message.is_none() {
                            self.show_raw_input = false;
                            self.raw_input.clear();
                        }
                    }
                    if ui.button("✕ Cancel").clicked() {
                        self.show_raw_input = false;
                    }
                });
                
                ui.separator();
                
                ui.label("Paste your rdfind output below:");
                
                egui::ScrollArea::both().show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.raw_input)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(20)
                            .hint_text("Paste rdfind output here...")
                    );
                });
            });
    }

    fn render_toasts(&mut self, ctx: &egui::Context) {
        // Remove expired toasts
        self.toasts.retain(|t| !t.is_expired());
        
        // Render active toasts
        let screen_rect = ctx.screen_rect();
        let toast_width = 400.0;
        
        for (idx, toast) in self.toasts.iter().enumerate() {
            let opacity = toast.opacity();
            let y_offset = screen_rect.height() - 80.0 - (idx as f32 * 60.0);
            
            let bg_color = if toast.is_error {
                egui::Color32::from_rgba_unmultiplied(180, 60, 60, (opacity * 230.0) as u8)
            } else {
                egui::Color32::from_rgba_unmultiplied(60, 140, 60, (opacity * 230.0) as u8)
            };
            
            egui::Area::new(egui::Id::new(format!("toast_{}", idx)))
                .fixed_pos(egui::pos2(
                    (screen_rect.width() - toast_width) / 2.0,
                    y_offset
                ))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(bg_color)
                        .rounding(8.0)
                        .inner_margin(egui::Margin::symmetric(16.0, 12.0))
                        .shadow(egui::epaint::Shadow {
                            offset: egui::vec2(0.0, 2.0),
                            blur: 8.0,
                            spread: 0.0,
                            color: egui::Color32::from_black_alpha(60),
                        })
                        .show(ui, |ui| {
                            ui.set_min_width(toast_width - 32.0);
                            ui.horizontal(|ui| {
                                let icon = if toast.is_error { "⚠" } else { "✓" };
                                ui.label(
                                    egui::RichText::new(icon)
                                        .size(18.0)
                                        .color(egui::Color32::WHITE)
                                );
                                ui.label(
                                    egui::RichText::new(&toast.message)
                                        .color(egui::Color32::WHITE)
                                );
                            });
                        });
                });
        }
        
        // Request repaint if we have toasts (for animation)
        if !self.toasts.is_empty() {
            ctx.request_repaint();
        }
    }

}

impl eframe::App for RdfindPlannerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Check for pending session data (WASM only)
        #[cfg(target_arch = "wasm32")]
        self.check_pending_session();
        
        // Handle file drops
        ctx.input(|i| {
            for file in &i.raw.dropped_files {
                if let Some(bytes) = &file.bytes {
                    if let Ok(content) = String::from_utf8(bytes.to_vec()) {
                        self.parse_content(&content);
                    }
                }
            }
        });
        
        // Build visible items list BEFORE handling keyboard input
        self.build_visible_items();
        
        // Handle keyboard input
        self.handle_keyboard_input(ctx);
        
        // Render modals
        self.render_script_preview_modal(ctx);
        self.render_raw_input_modal(ctx);
        
        // Render toasts
        self.render_toasts(ctx);
        
        // Main panel
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.render_header(ui);
                self.render_file_input(ui);
                self.render_statistics(ui);
                self.render_keyboard_legend(ui);
                self.render_toolbar(ui);
                self.render_file_tree(ui, ctx);
                self.render_script_generation(ui);
            });
        });
        
        // Reset scroll flag after rendering
        self.scroll_to_focused = false;
    }
}
