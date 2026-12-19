#include "darkwolf/browser/page_insights.h"

#include <cstdint>
#include <map>
#include <set>
#include <utility>
#include <vector>

#include "base/feature_list.h"
#include "base/functional/bind.h"
#include "base/memory/weak_ptr.h"
#include "base/strings/utf_string_conversions.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "content/public/browser/browser_context.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/weak_document_ptr.h"
#include "content/public/browser/web_contents.h"
#include "darkwolf/browser/feature_flags.h"
#include "darkwolf/browser/page_insights_diff.h"
#include "ui/accessibility/ax_mode.h"
#include "ui/accessibility/ax_node_data.h"
#include "ui/accessibility/ax_tree_update.h"
#include "url/gurl.h"

namespace darkwolf {
namespace {

constexpr size_t kMaxTextBytes = 16000;
constexpr size_t kMaxNodes = 3000;

bool Enabled() {
  return base::FeatureList::IsEnabled(kPageInsights);
}

// A snapshot is valid only while the exact same primary document is active.
// Checking the URL as well also rejects same-document URL changes.
struct Target {
  base::WeakPtr<content::WebContents> contents;
  content::WeakDocumentPtr document;
  GURL url;

  bool Valid() const {
    if (!contents || contents->GetBrowserContext()->IsOffTheRecord() ||
        contents->GetLastCommittedURL() != url) {
      return false;
    }
    auto* frame = document.AsRenderFrameHostIfValid();
    return frame && frame == contents->GetPrimaryMainFrame() &&
           frame->IsActive() && frame->IsRenderFrameLive() &&
           !frame->IsErrorDocument();
  }
};

std::optional<Target> GetTarget(content::WebContents* contents) {
  if (!contents || contents->GetBrowserContext()->IsOffTheRecord() ||
      !contents->GetLastCommittedURL().SchemeIsHTTPOrHTTPS()) {
    return std::nullopt;
  }
  auto* frame = contents->GetPrimaryMainFrame();
  if (!frame || !frame->IsActive() || !frame->IsRenderFrameLive() ||
      frame->IsErrorDocument()) {
    return std::nullopt;
  }
  return Target{contents->GetWeakPtr(), frame->GetWeakDocumentPtr(),
                contents->GetLastCommittedURL()};
}

using TextCallback = base::OnceCallback<void(std::optional<std::string>)>;

void OnSnapshot(Target target, TextCallback callback, ui::AXTreeUpdate& update) {
  if (!Enabled() || !target.Valid() || update.nodes.empty()) {
    std::move(callback).Run(std::nullopt);
    return;
  }

  std::map<ui::AXNodeID, const ui::AXNodeData*> nodes;
  for (const auto& node : update.nodes) nodes.emplace(node.id, &node);
  std::vector<ui::AXNodeID> pending = {update.root_id};
  std::set<ui::AXNodeID> visited;
  std::string text;
  while (!pending.empty() && visited.size() < kMaxNodes &&
         text.size() < kMaxTextBytes) {
    const auto id = pending.back();
    pending.pop_back();
    auto found = nodes.find(id);
    if (found == nodes.end() || !visited.insert(id).second) continue;
    const auto& node = *found->second;
    // Avoid form values, editable content, hidden nodes and their children.
    if (node.IsTextField() || node.IsPasswordField() ||
        node.HasState(ax::mojom::State::kEditable) || node.IsInvisible()) {
      continue;
    }
    if (node.role == ax::mojom::Role::kStaticText) {
      const auto& name = node.GetStringAttribute(ax::mojom::StringAttribute::kName);
      if (!name.empty() && name.size() + text.size() + 1 <= kMaxTextBytes) {
        text.append(name).append("\n");
      }
    }
    pending.insert(pending.end(), node.child_ids.rbegin(), node.child_ids.rend());
  }
  std::move(callback).Run(std::move(text));
}

void Capture(Target target, TextCallback callback) {
  if (!Enabled() || !target.Valid()) {
    std::move(callback).Run(std::nullopt);
    return;
  }
  auto* contents = target.contents.get();
  contents->RequestAXTreeSnapshot(
      base::BindOnce(&OnSnapshot, std::move(target), std::move(callback)),
      ui::kAXModeWebContentsOnly, kMaxNodes, base::Seconds(3),
      content::WebContents::AXTreeSnapshotPolicy::kSameOriginDirectDescendants);
}

PageDiff MakeDiff(const std::string& before, const std::string& after) {
  auto diff = DiffPageText(before, after);
  return {base::UTF8ToUTF16(diff.formatted), diff.added, diff.removed};
}

}  // namespace

class PageInsights::Impl {
 public:
  void Compare(content::WebContents* left, content::WebContents* right,
               CompareCallback callback) {
    auto first = GetTarget(left);
    auto second = GetTarget(right);
    if (!Enabled() || !first || !second) {
      std::move(callback).Run(std::nullopt);
      return;
    }
    Capture(*first, base::BindOnce(&Impl::OnLeft, weak_factory_.GetWeakPtr(),
                                   *first, *second, std::move(callback)));
  }

  bool StartWatching(content::WebContents* contents, WatchCallback callback) {
    if (!Enabled() || callback.is_null()) return false;
    auto target = GetTarget(contents);
    if (!target) return false;
    StopWatching();
    watched_ = target->contents;
    watch_url_ = target->url;
    watch_callback_ = std::move(callback);
    const uint64_t generation = generation_;
    capture_pending_ = true;
    Capture(*target, base::BindOnce(&Impl::OnWatchSample,
                                    weak_factory_.GetWeakPtr(), generation));
    // Capture may complete synchronously when the target becomes invalid.
    if (generation != generation_) return false;
    timer_.Start(FROM_HERE, base::Seconds(30),
                 base::BindRepeating(&Impl::Tick, weak_factory_.GetWeakPtr()));
    return true;
  }

  void StopWatching() {
    ++generation_;
    timer_.Stop();
    watched_.reset();
    watch_url_ = GURL();
    watch_callback_.Reset();
    baseline_.reset();
    capture_pending_ = false;
  }

  bool IsWatching(content::WebContents* contents) const {
    return Enabled() && contents && watched_.get() == contents &&
           contents->GetLastCommittedURL() == watch_url_;
  }

 private:
  void OnLeft(Target left, Target right, CompareCallback callback,
              std::optional<std::string> text) {
    if (!Enabled() || !text || !left.Valid() || !right.Valid()) {
      std::move(callback).Run(std::nullopt);
      return;
    }
    Capture(right, base::BindOnce(&Impl::OnRight, weak_factory_.GetWeakPtr(),
                                  std::move(left), right, std::move(*text),
                                  std::move(callback)));
  }

  void OnRight(Target left, Target right, std::string first,
               CompareCallback callback, std::optional<std::string> second) {
    if (!Enabled() || !second || !left.Valid() || !right.Valid()) {
      std::move(callback).Run(std::nullopt);
      return;
    }
    std::move(callback).Run(MakeDiff(first, *second));
  }

  void Tick() {
    if (!Enabled() || !IsWatching(watched_.get())) {
      StopWatching();
      return;
    }
    if (capture_pending_) return;
    auto target = GetTarget(watched_.get());
    if (!target) return;  // A same-URL reload may be in progress.
    capture_pending_ = true;
    Capture(*target, base::BindOnce(&Impl::OnWatchSample,
                                    weak_factory_.GetWeakPtr(), generation_));
  }

  void OnWatchSample(uint64_t generation, std::optional<std::string> text) {
    if (generation != generation_) return;
    capture_pending_ = false;
    if (!Enabled() || !IsWatching(watched_.get())) {
      StopWatching();
      return;
    }
    if (!text) return;
    if (!baseline_) {
      baseline_ = std::move(*text);
      return;
    }
    auto diff = MakeDiff(*baseline_, *text);
    baseline_ = std::move(*text);
    if (!diff.added && !diff.removed) return;
    // Copy the callback and URL because the receiver may stop or destroy us.
    auto callback = watch_callback_;
    auto url = watch_url_;
    if (callback) callback.Run(url, diff);
  }

  base::WeakPtr<content::WebContents> watched_;
  GURL watch_url_;
  WatchCallback watch_callback_;
  std::optional<std::string> baseline_;
  base::RepeatingTimer timer_;
  uint64_t generation_ = 0;
  bool capture_pending_ = false;
  base::WeakPtrFactory<Impl> weak_factory_{this};
};

PageInsights::PageInsights() : impl_(std::make_unique<Impl>()) {}
PageInsights::~PageInsights() = default;

void PageInsights::Compare(content::WebContents* left, content::WebContents* right,
                           CompareCallback callback) {
  impl_->Compare(left, right, std::move(callback));
}

bool PageInsights::StartWatching(content::WebContents* contents,
                                 WatchCallback callback) {
  return impl_->StartWatching(contents, std::move(callback));
}

void PageInsights::StopWatching() {
  impl_->StopWatching();
}

bool PageInsights::IsWatching(content::WebContents* contents) const {
  return impl_->IsWatching(contents);
}

}  // namespace darkwolf
