#ifndef DARKWOLF_BROWSER_SPATIAL_WORKSPACE_VIEW_H_
#define DARKWOLF_BROWSER_SPATIAL_WORKSPACE_VIEW_H_

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/task/sequenced_task_runner.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "components/tab_groups/tab_group_id.h"
#include "darkwolf/browser/page_insights.h"
#include "darkwolf/browser/workspace_snapshot.h"
#include "ui/gfx/geometry/point_f.h"
#include "ui/shell_dialogs/select_file_dialog.h"
#include "ui/views/view.h"

class GURL;

class BrowserWindowInterface;
namespace gfx {
class Point;
}

namespace content {
class WebContents;
}
namespace ui {
struct SelectedFileInfo;
}

namespace views {
class Label;
class MdTextButton;
class DialogDelegate;
class Widget;
}

namespace darkwolf {

// A native Views surface. The browser must detach its normal WebView before
// AttachTabs(), and call DetachTabs() before reattaching it or changing tabs.
// The WebContents remain owned by the tab strip throughout.
class SpatialWorkspaceView : public views::View,
                             public ui::SelectFileDialog::Listener {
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
  bool AcceleratorPressed(const ui::Accelerator& accelerator) override;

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
  void RunWorkspaceAction(int action);
  void ShowPalette();
  void SaveSnapshot();
  void SaveSnapshotNamed(std::u16string name);
  void RestoreSnapshot();
  void ConfirmSnapshot(WorkspaceSnapshot snapshot);
  void ApplySnapshot(WorkspaceSnapshot snapshot);
  WorkspaceSnapshot CaptureSnapshot() const;
  void LoadSnapshots();
  void SnapshotsLoaded(std::vector<WorkspaceSnapshot> snapshots);
  void PersistSnapshot(WorkspaceSnapshot snapshot);
  void SnapshotSaved(std::optional<std::vector<WorkspaceSnapshot>> snapshots);
  void ChoosePortableFile(bool export_file);
  void FileSelected(const ui::SelectedFileInfo& file, int index) override;
  void FileSelectionCanceled() override;
  void PortableImported(std::optional<WorkspaceSnapshot> snapshot);
  void SuggestGroups();
  void GroupHost(std::string host);
  void ComparePageText();
  void TogglePageWatch();
  void PageChanged(const GURL& url, const PageDiff& diff);
  void ShowLastPageChange();
  void ShowToolDialog(std::unique_ptr<views::DialogDelegate> delegate);
  void CloseToolDialog(int generation);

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
  bool snapshots_loaded_ = false;
  bool snapshots_loading_ = false;
  int pending_snapshot_action_ = 0;
  bool exporting_ = false;
  std::vector<WorkspaceSnapshot> snapshots_;
  std::optional<WorkspaceSnapshot> pending_export_;
  scoped_refptr<base::SequencedTaskRunner> storage_runner_;
  scoped_refptr<ui::SelectFileDialog> file_dialog_;
  std::unique_ptr<PageInsights> page_insights_;
  std::optional<PageDiff> last_diff_;
  std::string last_diff_url_;
  std::unique_ptr<views::DialogDelegate> tool_dialog_delegate_;
  std::unique_ptr<views::Widget> tool_dialog_widget_;
  int tool_dialog_generation_ = 0;
  base::WeakPtrFactory<SpatialWorkspaceView> weak_factory_{this};
  // Tab attachment invalidates weak_factory_, while tools survive refreshes.
  base::WeakPtrFactory<SpatialWorkspaceView> tools_weak_factory_{this};
};

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_SPATIAL_WORKSPACE_VIEW_H_
