#ifndef DARKWOLF_BROWSER_PAGE_INSIGHTS_DIFF_H_
#define DARKWOLF_BROWSER_PAGE_INSIGHTS_DIFF_H_

#include <cstddef>
#include <string>
#include <string_view>

namespace darkwolf {

struct PageTextDiff {
  std::string formatted;
  size_t added = 0;
  size_t removed = 0;
};

// Compares normalized lines with bounded work and bounded display output.
// Inputs are UTF-8 page text. The result is also UTF-8.
PageTextDiff DiffPageText(std::string_view before, std::string_view after);

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_PAGE_INSIGHTS_DIFF_H_
