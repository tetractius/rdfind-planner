use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Represents a single file entry from rdfind output
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub size: u64,
    pub is_original: bool,
    pub group_id: usize,
    pub depth: i32,
    pub device: u64,
    pub inode: u64,
    pub priority: i32,
}

/// A group of duplicate files
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub id: usize,
    pub size: u64,
    pub original: FileEntry,
    pub duplicates: Vec<FileEntry>,
}

/// Result of parsing rdfind output
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RdfindData {
    pub groups: Vec<DuplicateGroup>,
    pub total_files: usize,
    pub total_duplicates: usize,
    pub total_wasted_space: u64,
}

impl RdfindData {
    /// Parse rdfind output from text content
    pub fn parse(content: &str) -> Result<Self, String> {
        let mut groups: HashMap<usize, (Option<FileEntry>, Vec<FileEntry>)> = HashMap::new();
        let mut current_group_id = 0;
        let mut total_files = 0;
        let mut total_duplicates = 0;

        for line in content.lines() {
            let line = line.trim();
            
            // Skip empty lines and comments
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // Parse the line based on rdfind output format
            // Format: DUPTYPE_X id depth size device inode priority path
            let parts: Vec<&str> = line.splitn(8, char::is_whitespace)
                .filter(|s| !s.is_empty())
                .collect();

            if parts.len() < 8 {
                // Try alternative format (just paths with indicators)
                if let Some(entry) = Self::parse_simple_format(line, current_group_id) {
                    total_files += 1;
                    let group_id = entry.group_id;
                    let is_original = entry.is_original;
                    
                    if is_original {
                        current_group_id += 1;
                        groups.entry(group_id).or_insert((None, Vec::new())).0 = Some(entry);
                    } else {
                        total_duplicates += 1;
                        groups.entry(group_id).or_insert((None, Vec::new())).1.push(entry);
                    }
                }
                continue;
            }

            let dup_type = parts[0];
            let is_original = dup_type.contains("FIRST") || dup_type == "DUPTYPE_FIRST_OCCURRENCE";
            
            let group_id: usize = parts[1].parse().unwrap_or(current_group_id);
            let depth: i32 = parts[2].parse().unwrap_or(0);
            let size: u64 = parts[3].parse().unwrap_or(0);
            let device: u64 = parts[4].parse().unwrap_or(0);
            let inode: u64 = parts[5].parse().unwrap_or(0);
            let priority: i32 = parts[6].parse().unwrap_or(0);
            let path = parts[7].to_string();

            let entry = FileEntry {
                path,
                size,
                is_original,
                group_id,
                depth,
                device,
                inode,
                priority,
            };

            total_files += 1;

            if is_original {
                current_group_id = group_id;
                groups.entry(group_id).or_insert((None, Vec::new())).0 = Some(entry);
            } else {
                total_duplicates += 1;
                groups.entry(group_id).or_insert((None, Vec::new())).1.push(entry);
            }
        }

        // Convert HashMap to Vec<DuplicateGroup>
        let mut result_groups: Vec<DuplicateGroup> = Vec::new();
        let mut total_wasted_space: u64 = 0;

        for (id, (original_opt, duplicates)) in groups {
            if let Some(original) = original_opt {
                let group_wasted = original.size * duplicates.len() as u64;
                total_wasted_space += group_wasted;

                result_groups.push(DuplicateGroup {
                    id,
                    size: original.size,
                    original,
                    duplicates,
                });
            }
        }

        // Sort by group id
        result_groups.sort_by_key(|g| g.id);

        if result_groups.is_empty() {
            return Err("No duplicate groups found in the file. Please check the rdfind output format.".to_string());
        }

        Ok(RdfindData {
            groups: result_groups,
            total_files,
            total_duplicates,
            total_wasted_space,
        })
    }

    /// Try to parse a simple format line
    fn parse_simple_format(_line: &str, _current_group: usize) -> Option<FileEntry> {
        // Some rdfind outputs use simpler formats like:
        // # (original) /path/to/file
        // (duplicate) /path/to/dup
        
        // Currently not implemented - standard format is expected
        None
    }

    /// Format file size in human readable form
    pub fn format_size(bytes: u64) -> String {
        const KB: u64 = 1024;
        const MB: u64 = KB * 1024;
        const GB: u64 = MB * 1024;

        if bytes >= GB {
            format!("{:.2} GB", bytes as f64 / GB as f64)
        } else if bytes >= MB {
            format!("{:.2} MB", bytes as f64 / MB as f64)
        } else if bytes >= KB {
            format!("{:.2} KB", bytes as f64 / KB as f64)
        } else {
            format!("{} B", bytes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_rdfind_output() {
        let sample = r#"
# Automatically generated
# duptype id depth size device inode priority name
DUPTYPE_FIRST_OCCURRENCE 1 1 1024 123 456 1 /home/user/file1.txt
DUPTYPE_WITHIN_SAME_TREE -1 1 1024 123 789 1 /home/user/backup/file1.txt
DUPTYPE_WITHIN_SAME_TREE -1 2 1024 123 101 1 /home/user/old/file1.txt
DUPTYPE_FIRST_OCCURRENCE 2 1 2048 123 202 1 /home/user/photo.jpg
DUPTYPE_WITHIN_SAME_TREE -1 1 2048 123 303 1 /home/user/photos/photo.jpg
"#;

        let result = RdfindData::parse(sample).unwrap();
        assert_eq!(result.groups.len(), 2);
        assert_eq!(result.total_duplicates, 3);
    }
}
