#ifndef DARKWOLF_BROWSER_WORKSPACE_SNAPSHOT_H_
#define DARKWOLF_BROWSER_WORKSPACE_SNAPSHOT_H_

#include <optional>
#include <string>
#include <vector>

namespace darkwolf {

// Only HTTP(S) URLs are saved. User information is always removed. Portable
// files also omit query strings and fragments.
struct SnapshotTab {
  std::string url;
  int group = -1;
  bool agent_pinned = false;
};

struct SnapshotGroup {
  std::string title;
  int color = 0;
};

struct WorkspaceSnapshot {
  std::string name;
  std::vector<SnapshotTab> tabs;
  std::vector<SnapshotGroup> groups;
  int active_tab = 0;
  int orbit_group = -1;
  bool compare = false;
};

std::optional<std::string> SnapshotUrl(const std::string& url,
                                       bool portable = true);
std::string SerializeSnapshot(const WorkspaceSnapshot& snapshot);
std::optional<WorkspaceSnapshot> ParseSnapshot(const std::string& json);
std::string SerializeSnapshots(const std::vector<WorkspaceSnapshot>& snapshots);
std::vector<WorkspaceSnapshot> ParseSnapshots(const std::string& json);

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_WORKSPACE_SNAPSHOT_H_
