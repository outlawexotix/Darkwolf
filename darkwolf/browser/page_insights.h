#ifndef DARKWOLF_BROWSER_PAGE_INSIGHTS_H_
#define DARKWOLF_BROWSER_PAGE_INSIGHTS_H_

#include <cstddef>
#include <memory>
#include <optional>
#include <string>

#include "base/functional/callback.h"

class GURL;

namespace content {
class WebContents;
}

namespace darkwolf {

// A bounded, line-oriented comparison of visible page text.
struct PageDiff {
  std::u16string formatted;
  size_t added = 0;
  size_t removed = 0;
};

// Reads only existing, regular HTTP(S) tabs. Data stays in memory and is
// discarded when the comparison or watch ends. One live tab can be watched
// per instance. Watching never reloads a page or sends a network request.
class PageInsights {
 public:
  using CompareCallback = base::OnceCallback<void(std::optional<PageDiff>)>;
  using WatchCallback =
      base::RepeatingCallback<void(const GURL&, const PageDiff&)>;

  PageInsights();
  PageInsights(const PageInsights&) = delete;
  PageInsights& operator=(const PageInsights&) = delete;
  ~PageInsights();

  void Compare(content::WebContents* left, content::WebContents* right,
               CompareCallback callback);
  bool StartWatching(content::WebContents* contents, WatchCallback callback);
  void StopWatching();
  bool IsWatching(content::WebContents* contents) const;

 private:
  class Impl;
  std::unique_ptr<Impl> impl_;
};

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_PAGE_INSIGHTS_H_
