#include "darkwolf/browser/page_insights_diff.h"

#include <algorithm>
#include <cstdint>
#include <string>
#include <utility>
#include <vector>

namespace darkwolf {
namespace {

constexpr size_t kMaxTextBytes = 16000;
constexpr size_t kMaxLines = 200;
constexpr size_t kMaxDisplayedLines = 120;

bool IsSpace(char c) {
  return c == ' ' || c == '\t' || c == '\r' || c == '\n';
}

std::vector<std::string> Lines(std::string_view text) {
  text = text.substr(0, kMaxTextBytes);
  std::vector<std::string> lines;
  while (!text.empty()) {
    // Preserve the remaining text as one line after the limit is reached.
    const size_t end = lines.size() + 1 == kMaxLines
                           ? text.size()
                           : text.find('\n');
    const std::string_view line = text.substr(0, end);
    std::string normalized;
    bool space = false;
    for (char c : line) {
      if (IsSpace(c)) {
        space = !normalized.empty();
      } else {
        if (space) normalized.push_back(' ');
        normalized.push_back(c);
        space = false;
      }
    }
    if (!normalized.empty()) lines.push_back(std::move(normalized));
    if (end == std::string_view::npos || end == text.size()) break;
    text.remove_prefix(end + 1);
  }
  return lines;
}

struct Edit {
  char kind;
  std::string text;
};

}  // namespace

PageTextDiff DiffPageText(std::string_view before, std::string_view after) {
  const auto a = Lines(before);
  const auto b = Lines(after);
  const size_t width = b.size() + 1;
  std::vector<uint16_t> lengths((a.size() + 1) * width, 0);
  for (size_t i = a.size(); i-- > 0;) {
    for (size_t j = b.size(); j-- > 0;) {
      lengths[i * width + j] = a[i] == b[j]
          ? 1 + lengths[(i + 1) * width + j + 1]
          : std::max(lengths[(i + 1) * width + j],
                     lengths[i * width + j + 1]);
    }
  }

  PageTextDiff result;
  std::vector<Edit> edits;
  size_t i = 0, j = 0;
  while (i < a.size() || j < b.size()) {
    if (i < a.size() && j < b.size() && a[i] == b[j]) {
      edits.push_back({' ', a[i++]});
      ++j;
    } else if (i < a.size() &&
               (j == b.size() || lengths[(i + 1) * width + j] >=
                                     lengths[i * width + j + 1])) {
      edits.push_back({'-', a[i++]});
      ++result.removed;
    } else {
      edits.push_back({'+', b[j++]});
      ++result.added;
    }
  }
  if (!result.added && !result.removed) {
    result.formatted = "No text differences.";
    return result;
  }

  size_t displayed = 0;
  bool omitted = false;
  for (size_t k = 0; k < edits.size(); ++k) {
    // Show one line of context around changes.
    if (edits[k].kind == ' ' &&
        (k == 0 || edits[k - 1].kind == ' ') &&
        (k + 1 == edits.size() || edits[k + 1].kind == ' ')) {
      continue;
    }
    if (displayed++ >= kMaxDisplayedLines) {
      omitted = true;
      break;
    }
    result.formatted.push_back(edits[k].kind);
    result.formatted.push_back(' ');
    result.formatted.append(edits[k].text);
    result.formatted.push_back('\n');
  }
  if (omitted) result.formatted.append("[Additional changes omitted.]\n");
  return result;
}

}  // namespace darkwolf
