#include "darkwolf/browser/workspace_snapshot.h"

#include <algorithm>
#include <string_view>
#include <utility>

#include "base/json/json_reader.h"
#include "base/json/json_writer.h"
#include "base/strings/string_util.h"
#include "base/values.h"
#include "components/tab_groups/tab_group_color.h"
#include "url/gurl.h"

namespace darkwolf {
namespace {

constexpr size_t kMaxTabs = 100;
constexpr size_t kMaxSnapshots = 20;
constexpr size_t kMaxName = 80;
constexpr size_t kMaxJson = 8 * 1024 * 1024;

std::string LimitName(std::string_view name) {
  return std::string(base::TruncateUTF8ToByteSize(name, kMaxName));
}

base::DictValue Encode(const WorkspaceSnapshot& snapshot, bool portable) {
  base::DictValue result;
  result.Set("version", 1);
  result.Set("name", LimitName(snapshot.name));
  base::ListValue tabs;
  for (const auto& tab : snapshot.tabs) {
    if (tabs.size() == kMaxTabs) break;
    auto url = SnapshotUrl(tab.url, portable);
    if (!url) continue;
    base::DictValue item;
    item.Set("url", *url);
    item.Set("group", tab.group);
    item.Set("agent_pinned", tab.agent_pinned);
    tabs.Append(std::move(item));
  }
  base::ListValue groups;
  for (const auto& group : snapshot.groups) {
    if (groups.size() == kMaxTabs) break;
    base::DictValue item;
    item.Set("title", LimitName(group.title));
    item.Set("color", group.color);
    groups.Append(std::move(item));
  }
  result.Set("tabs", std::move(tabs));
  result.Set("groups", std::move(groups));
  result.Set("active_tab", snapshot.active_tab);
  result.Set("orbit_group", snapshot.orbit_group);
  result.Set("compare", snapshot.compare);
  return result;
}

std::optional<WorkspaceSnapshot> Decode(const base::DictValue& dict,
                                        bool portable) {
  if (dict.FindInt("version") != 1) return std::nullopt;
  const auto* tabs = dict.FindList("tabs");
  const auto* groups = dict.FindList("groups");
  if (!tabs || tabs->empty() || tabs->size() > kMaxTabs ||
      !groups || groups->size() > kMaxTabs) {
    return std::nullopt;
  }
  WorkspaceSnapshot result;
  if (const auto* name = dict.FindString("name")) {
    result.name = LimitName(*name);
  }
  if (result.name.empty()) result.name = "Workspace";
  for (const auto& value : *groups) {
    if (!value.is_dict()) return std::nullopt;
    const auto& group = value.GetDict();
    const auto* title = group.FindString("title");
    int color = group.FindInt("color").value_or(0);
    if (color < 0 ||
        color >= static_cast<int>(tab_groups::TabGroupColorId::kNumEntries)) {
      color = 0;
    }
    result.groups.push_back({title ? LimitName(*title) : "", color});
  }
  for (const auto& value : *tabs) {
    if (!value.is_dict()) return std::nullopt;
    const auto& tab = value.GetDict();
    const auto* raw_url = tab.FindString("url");
    auto url = raw_url ? SnapshotUrl(*raw_url, portable) : std::nullopt;
    if (!url) return std::nullopt;
    int group = tab.FindInt("group").value_or(-1);
    if (group < -1 || group >= static_cast<int>(result.groups.size())) {
      group = -1;
    }
    result.tabs.push_back({std::move(*url), group,
                           tab.FindBool("agent_pinned").value_or(false)});
  }
  result.active_tab = std::clamp(dict.FindInt("active_tab").value_or(0), 0,
                                 static_cast<int>(result.tabs.size()) - 1);
  result.orbit_group = dict.FindInt("orbit_group").value_or(-1);
  if (result.orbit_group < -1 ||
      result.orbit_group >= static_cast<int>(result.groups.size())) {
    result.orbit_group = -1;
  }
  result.compare = dict.FindBool("compare").value_or(false);
  return result;
}

}  // namespace

std::optional<std::string> SnapshotUrl(const std::string& raw, bool portable) {
  if (raw.size() > 8192) return std::nullopt;
  GURL url(raw);
  if (!url.is_valid() || !url.SchemeIsHTTPOrHTTPS()) return std::nullopt;
  GURL::Replacements replacements;
  replacements.ClearUsername();
  replacements.ClearPassword();
  if (portable) {
    replacements.ClearQuery();
    replacements.ClearRef();
  }
  GURL safe = url.ReplaceComponents(replacements);
  if (!safe.is_valid() || safe.spec().size() > 2048) return std::nullopt;
  return safe.spec();
}

std::string SerializeSnapshot(const WorkspaceSnapshot& snapshot) {
  std::string result;
  base::JSONWriter::Write(Encode(snapshot, true), &result);
  return result;
}

std::optional<WorkspaceSnapshot> ParseSnapshot(const std::string& json) {
  if (json.size() > kMaxJson) return std::nullopt;
  auto value = base::JSONReader::Read(json, base::JSON_PARSE_RFC);
  if (!value || !value->is_dict()) return std::nullopt;
  return Decode(value->GetDict(), true);
}

std::string SerializeSnapshots(const std::vector<WorkspaceSnapshot>& snapshots) {
  base::ListValue list;
  for (const auto& snapshot : snapshots) {
    if (list.size() == kMaxSnapshots) break;
    list.Append(Encode(snapshot, false));
  }
  std::string result;
  base::JSONWriter::Write(list, &result);
  return result;
}

std::vector<WorkspaceSnapshot> ParseSnapshots(const std::string& json) {
  std::vector<WorkspaceSnapshot> result;
  if (json.size() > kMaxJson) return result;
  auto value = base::JSONReader::Read(json, base::JSON_PARSE_RFC);
  if (!value || !value->is_list()) return result;
  for (const auto& item : value->GetList()) {
    if (result.size() == kMaxSnapshots) break;
    if (item.is_dict()) {
      if (auto snapshot = Decode(item.GetDict(), false)) {
        result.push_back(std::move(*snapshot));
      }
    }
  }
  return result;
}

}  // namespace darkwolf
