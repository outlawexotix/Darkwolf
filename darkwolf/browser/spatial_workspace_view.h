#ifndef DARKWOLF_BROWSER_SPATIAL_WORKSPACE_VIEW_H_
#define DARKWOLF_BROWSER_SPATIAL_WORKSPACE_VIEW_H_

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "components/tab_groups/tab_group_id.h"
#include "ui/gfx/geometry/point_f.h"
#include "ui/views/view.h"

class BrowserWindowInterface;
namespace gfx {
class Point;
}

namespace content {
class WebContents;
}

namespace views {
class Label;
class MdTextButton;
}

namespace darkwolf {

// A native Views surface. The browser must detach its normal WebView before
// AttachTabs(), and call DetachTabs() before reattaching it or changing tabs.
// The WebContents remain owned by the tab strip throughout.
class SpatialWorkspaceView : public views::View {
  METADATA_HEADER(SpatialWorkspaceView, views::View)

 public:
  using SelectCallback = base::RepeatingCallback<void(content::WebContents*)>;
  using NavigateCallback =
      base::RepeatingCallback<void(const std::u16string&)>;

  SpatialWorkspaceView(BrowserWindowInterface* window,
                       SelectCallback select_callback,
                       NavigateCallback navigate_callback,
                       base::RepeatingClosure standard_controls_callback);
  SpatialWorkspaceView(const SpatialWorkspaceView&) = delete;
  SpatialWorkspaceView& operator=(const SpatialWorkspaceView&) = delete;
  ~SpatialWorkspaceView() override;

  void AttachTabs();
  void DetachTabs();
  void RefreshActiveTab();
  void ScheduleRefresh();
  void SetAgentPanel(std::unique_ptr<views::View> panel);
  std::unique_ptr<views::View> TakeAgentPanel();
  void FocusAddress();
  bool IsWindowDragRegion(const gfx::Point& point) const;

  // views::View:
  void Layout(PassKey) override;
  void OnPaint(gfx::Canvas* canvas) override;
  bool OnMouseWheel(const ui::MouseWheelEvent& event) override;
  bool OnKeyPressed(const ui::KeyEvent& event) override;

 private:
  class Card;
  class Grip;
  class SelectionShield;
  class StartSurface;
  class ChromeBar;

  void Select(Card* card);
  void CompleteSelection(base::WeakPtr<content::WebContents> contents);
  void CloseCard(Card* card);
  void TogglePin(Card* card);
  bool IsPinned(content::WebContents* contents) const;
  void PruneAndSyncPins();
  void ToggleCompareMode();
  void CycleOrbitGroup();
  void ToggleAgentPanel();
  void UpdateOrbitControls();
  void Refresh();
  void PostCommand(int command);
  void PostNavigation(std::u16string text);
  void RunCommand(int command);
  void BeginDrag(const gfx::PointF& root_location);
  void ContinueDrag(const gfx::PointF& root_location);
  void EndDrag(const gfx::PointF& root_location);
  void StepOrbit(int direction);
  size_t NearestCardIndex() const;
  void SnapToNearestCard();
  void Animate();
  void UpdateScene();
  void StopAnimation();

  raw_ptr<BrowserWindowInterface> window_;
  SelectCallback select_callback_;
  NavigateCallback navigate_callback_;
  base::RepeatingClosure standard_controls_callback_;
  raw_ptr<views::View> scene_ = nullptr;
  raw_ptr<ChromeBar> chrome_bar_ = nullptr;
  raw_ptr<views::View> orbit_bar_ = nullptr;
  raw_ptr<views::Label> orbit_hint_ = nullptr;
  raw_ptr<views::MdTextButton> orbit_group_btn_ = nullptr;
  raw_ptr<views::MdTextButton> compare_btn_ = nullptr;
  raw_ptr<views::MdTextButton> orbit_left_ = nullptr;
  raw_ptr<views::MdTextButton> orbit_right_ = nullptr;
  raw_ptr<views::View> agent_panel_ = nullptr;
  raw_ptr<StartSurface> start_ = nullptr;
  std::vector<raw_ptr<Card>> cards_;
  std::vector<base::WeakPtr<content::WebContents>> pinned_;
  std::optional<tab_groups::TabGroupId> active_group_;
  bool compare_mode_ = false;
  bool agent_panel_visible_ = true;
  double angle_ = 0;
  double target_angle_ = 0;
  bool snapping_ = false;
  double velocity_ = 0;
  bool dragging_ = false;
  bool drag_moved_ = false;
  gfx::PointF last_pointer_;
  base::TimeTicks last_tick_;
  base::RepeatingTimer animation_;
  bool refresh_pending_ = false;
  base::WeakPtrFactory<SpatialWorkspaceView> weak_factory_{this};
};

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_SPATIAL_WORKSPACE_VIEW_H_
