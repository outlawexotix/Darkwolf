#include "darkwolf/browser/spatial_workspace_view.h"

#include <algorithm>
#include <cmath>
#include <numbers>
#include <utility>

#include "base/functional/bind.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/sequenced_task_runner.h"
#include "chrome/app/chrome_command_ids.h"
#include "chrome/browser/ui/browser_commands.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/tabs/tab_group_model.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "components/tab_groups/tab_group_visual_data.h"
#include "components/tabs/public/tab_group.h"
#include "content/public/browser/navigation_entry.h"
#include "content/public/browser/browser_context.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_observer.h"
#include "darkwolf/browser/native_agent_panel.h"
#include "third_party/skia/include/core/SkColor.h"
#include "ui/aura/window.h"
#include "ui/base/mojom/menu_source_type.mojom.h"
#include "ui/base/metadata/metadata_impl_macros.h"
#include "ui/accessibility/ax_enums.mojom.h"
#include "ui/compositor/layer.h"
#include "ui/events/event.h"
#include "ui/events/keycodes/keyboard_codes.h"
#include "ui/gfx/canvas.h"
#include "ui/gfx/geometry/point.h"
#include "ui/gfx/geometry/transform.h"
#include "ui/menus/simple_menu_model.h"
#include "ui/views/background.h"
#include "ui/views/accessibility/view_accessibility.h"
#include "ui/views/border.h"
#include "ui/views/controls/button/md_text_button.h"
#include "ui/views/controls/label.h"
#include "ui/views/controls/menu/menu_runner.h"
#include "ui/views/controls/textfield/textfield.h"
#include "ui/views/controls/textfield/textfield_controller.h"
#include "ui/views/controls/webview/webview.h"
#include "ui/views/controls/menu/menu_types.h"
#include "url/gurl.h"

namespace darkwolf {
namespace {

constexpr SkColor kBackground = SkColorSetRGB(9, 15, 24);
constexpr SkColor kPanel = SkColorSetRGB(18, 30, 41);
constexpr SkColor kEdge = SkColorSetRGB(49, 110, 107);
constexpr SkColor kLight = SkColorSetRGB(112, 230, 194);
constexpr SkColor kText = SkColorSetRGB(230, 244, 241);
constexpr SkColor kMuted = SkColorSetRGB(144, 171, 176);
constexpr double kTau = 2 * std::numbers::pi;
constexpr size_t kMaxVisibleCards = 5;
constexpr int kCaptionWidth = 160;
constexpr int kShowStandardControls = 1;

// The lightweight views below have no public metadata of their own.
template <typename T>
T* AddNativeView(views::View* parent, std::unique_ptr<T> child) {
  T* result = child.get();
  parent->AddChildView(std::unique_ptr<views::View>(std::move(child)));
  return result;
}

bool IsWebPage(content::WebContents* contents) {
  return contents && !contents->GetBrowserContext()->IsOffTheRecord() &&
         contents->GetLastCommittedURL().SchemeIsHTTPOrHTTPS() &&
         !contents->GetPrimaryMainFrame()->IsErrorDocument();
}

void DrawMark(gfx::Canvas* canvas, float x, float y, float scale) {
  // A small, geometric wolf mark drawn in native coordinates.
  constexpr float points[][4] = {
      {0, 1, 3, 0}, {3, 0, 4, 4}, {4, 4, 6, 5}, {6, 5, 8, 4},
      {8, 4, 9, 0}, {9, 0, 12, 1}, {12, 1, 11, 7},
      {11, 7, 9, 10}, {9, 10, 6, 13}, {6, 13, 3, 10},
      {3, 10, 1, 7}, {1, 7, 0, 1}, {2, 5, 5, 7},
      {5, 7, 6, 11}, {10, 5, 7, 7}, {7, 7, 6, 11},
      {3, 3, 4, 4}, {9, 3, 8, 4}};
  for (const auto& p : points) {
    canvas->DrawLine(gfx::PointF(x + p[0] * scale, y + p[1] * scale),
                     gfx::PointF(x + p[2] * scale, y + p[3] * scale), kLight);
  }
}

}  // namespace

class SpatialWorkspaceView::Grip : public views::View {
 public:
  Grip(SpatialWorkspaceView* owner, Card* card)
      : owner_(owner), card_(card) {
    label_ = AddChildView(std::make_unique<views::Label>());
    label_->SetEnabledColor(kText);
    label_->SetHorizontalAlignment(gfx::ALIGN_LEFT);
    label_->SetHandlesTooltips(false);
    pin_button_ = AddChildView(std::make_unique<views::MdTextButton>(
        base::BindRepeating(&SpatialWorkspaceView::TogglePin,
                            base::Unretained(owner), base::Unretained(card)),
        u"Pin"));
    pin_button_->SetTooltipText(u"Pin or unpin this page as Darkwolf Agent context");
    close_button_ = AddChildView(std::make_unique<views::MdTextButton>(
        base::BindRepeating(&SpatialWorkspaceView::CloseCard,
                            base::Unretained(owner), base::Unretained(card)),
        u"×"));
    close_button_->SetTooltipText(u"Close tab");
  }

  void SetTitle(const std::u16string& title) { label_->SetText(title); }

  void SetPinned(bool pinned) {
    pin_button_->SetText(pinned ? u"● Agent" : u"◎ Agent");
    pin_button_->SetBgColorOverride(pinned ? kLight : kPanel);
    pin_button_->SetEnabledTextColors(pinned ? kBackground : kMuted);
  }

  void Layout(PassKey) override {
    const int close_w = 30;
    const int pin_w = 74;
    const int pad = 4;
    const int controls_w = close_w + pin_w + pad * 3;
    label_->SetBounds(12, 0, std::max(0, width() - controls_w - 16), height());
    pin_button_->SetBounds(std::max(12, width() - close_w - pin_w - pad * 2), 5,
                           pin_w, std::max(0, height() - 10));
    close_button_->SetBounds(std::max(12, width() - close_w - pad), 5,
                             close_w, std::max(0, height() - 10));
  }

  bool OnMousePressed(const ui::MouseEvent& event) override {
    if (!event.IsOnlyLeftMouseButton()) {
      return false;
    }
    down_ = event.root_location_f();
    moved_ = false;
    owner_->BeginDrag(down_);
    return true;
  }

  bool OnMouseDragged(const ui::MouseEvent& event) override {
    const gfx::PointF point = event.root_location_f();
    if (std::abs(point.x() - down_.x()) + std::abs(point.y() - down_.y()) > 5) {
      moved_ = true;
    }
    if (moved_) {
      owner_->ContinueDrag(point);
    }
    return true;
  }

  void OnMouseReleased(const ui::MouseEvent& event) override {
    if (moved_) {
      owner_->EndDrag(event.root_location_f());
    } else {
      owner_->EndDrag(down_);
      owner_->Select(card_);
    }
  }

  void OnMouseCaptureLost() override { owner_->EndDrag(down_); }

 private:
  raw_ptr<SpatialWorkspaceView> owner_;
  raw_ptr<Card> card_;
  raw_ptr<views::Label> label_;
  raw_ptr<views::MdTextButton> pin_button_;
  raw_ptr<views::MdTextButton> close_button_;
  gfx::PointF down_;
  bool moved_ = false;
};

class SpatialWorkspaceView::SelectionShield : public views::View {
 public:
  SelectionShield(SpatialWorkspaceView* owner, Card* card)
      : owner_(owner), card_(card) {
    // Place the native hit target above the WebView's native layer.
    SetPaintToLayer(ui::LAYER_NOT_DRAWN);
    GetViewAccessibility().SetRole(ax::mojom::Role::kButton);
    SetAccessibleName(u"Focus browser panel");
    SetFocusBehavior(FocusBehavior::ALWAYS);
  }

  bool OnMousePressed(const ui::MouseEvent& event) override {
    return event.IsOnlyLeftMouseButton();
  }
  void OnMouseReleased(const ui::MouseEvent& event) override {
    owner_->Select(card_);
  }
  bool OnKeyPressed(const ui::KeyEvent& event) override {
    if (event.key_code() == ui::VKEY_RETURN || event.key_code() == ui::VKEY_SPACE) {
      owner_->Select(card_);
      return true;
    }
    return false;
  }

 private:
  raw_ptr<SpatialWorkspaceView> owner_;
  raw_ptr<Card> card_;
};

class SpatialWorkspaceView::Card : public views::View,
                                    public content::WebContentsObserver {
 public:
  Card(SpatialWorkspaceView* owner, content::WebContents* contents,
       bool active)
      : content::WebContentsObserver(contents), owner_(owner), active_(active) {
    SetVisible(false);
    SetPaintToLayer(ui::LAYER_TEXTURED);
    SetBackground(views::CreateSolidBackground(kPanel));
    SetBorder(views::CreateRoundedRectBorder(2, 10, active ? kLight : kEdge));
    grip_ = AddNativeView(this, std::make_unique<Grip>(owner, this));
    web_ = AddChildView(std::make_unique<views::WebView>());
    shield_ = AddNativeView(this, std::make_unique<SelectionShield>(owner, this));
    UpdateTitle();
  }

  ~Card() override { Detach(); }

  void Present(bool present) {
    if (present == presented_) {
      return;
    }
    if (!present) {
      Detach();
      SetVisible(false);
      return;
    }
    auto* contents = web_contents();
    if (!IsWebPage(contents)) {
      SetVisible(false);
      return;
    }
    old_visibility_ = contents->GetVisibility();
    auto* native = contents->GetNativeView();
    if (!native) {
      SetVisible(false);
      return;
    }
    original_transform_ = native->transform();
    original_targeting_ = native->event_targeting_policy();
    web_->SetWebContents(contents);
    if (old_visibility_ != content::Visibility::VISIBLE) {
      contents->UpdateWebContentsVisibility(content::Visibility::VISIBLE);
    }
    presented_ = true;
    web_->SetCanProcessEventsWithinSubtree(active_);
    if (!active_) {
      native->SetEventTargetingPolicy(aura::EventTargetingPolicy::kNone);
    }
    shield_->SetVisible(!active_);
    SetVisible(true);
  }

  void Detach() {
    if (!presented_) {
      return;
    }
    auto* contents = web_contents();
    if (contents) {
      if (auto* native = contents->GetNativeView(); native && !native->is_destroying()) {
        native->SetTransform(original_transform_);
        native->SetEventTargetingPolicy(original_targeting_);
      }
    }
    web_->SetWebContents(nullptr);
    if (contents && old_visibility_ != content::Visibility::VISIBLE) {
      contents->UpdateWebContentsVisibility(old_visibility_);
    }
    presented_ = false;
  }

  void Layout(PassKey) override {
    const int w = width();
    const int h = height();
    constexpr int header = 38;
    grip_->SetBounds(2, 2, std::max(0, w - 4), header);
    grip_->DeprecatedLayoutImmediately();
    web_->SetBounds(2, header + 2, std::max(0, w - 4),
                    std::max(0, h - header - 4));
    shield_->SetBoundsRect(web_->bounds());
  }

  void SetActive(bool active) {
    if (active_ == active) return;
    active_ = active;
    UpdateVisualStyle();
    UpdateTitle();
  }

  void SetPinned(bool pinned) {
    pinned_ = pinned;
    grip_->SetPinned(pinned);
    UpdateVisualStyle();
  }

  bool active() const { return active_; }
  bool pinned() const { return pinned_; }

  content::WebContents* contents() { return web_contents(); }

  // NativeViewHost converts its bounds to an axis-aligned widget rectangle.
  // Its native layer is already a child of the host layer, which inherits
  // the card projection. Undo the axis-aligned origin in host coordinates so
  // the projection is applied exactly once.
  void UpdateNativeTransform(bool centered, bool allow_compare_input = false) {
    if (!presented_ || !GetWidget() || !web_contents()) {
      return;
    }
    auto* native = web_contents()->GetNativeView();
    if (!native || native->is_destroying()) {
      return;
    }
    if (last_card_size_ != size()) {
      last_card_size_ = size();
      DeprecatedLayoutImmediately();
      web_->holder()->SetNativeViewSize(web_->size());
      web_->holder()->DeprecatedLayoutImmediately();
    }
    if (!native->layer() || web_->size().IsEmpty()) {
      return;
    }
    const gfx::Rect layer_bounds = native->layer()->bounds();
    gfx::Transform transform;
    transform.Translate(-layer_bounds.x(), -layer_bounds.y());
    transform.PreConcat(original_transform_);
    native->SetTransform(transform);
    // Only the centered active surface (or flattened comparison panels) accepts
    // page input. Other surfaces select their tab through the native shield.
    const bool interactive = (active_ && centered) || allow_compare_input;
    native->SetEventTargetingPolicy(
        interactive ? original_targeting_ : aura::EventTargetingPolicy::kNone);
    web_->SetCanProcessEventsWithinSubtree(interactive);
    shield_->SetVisible(!interactive);
  }

 private:
  void UpdateVisualStyle() {
    SetBorder(views::CreateRoundedRectBorder(
        2, 10, (active_ || pinned_) ? kLight : kEdge));
  }

  void UpdateTitle() {
    if (auto* contents = web_contents()) {
      std::u16string title = contents->GetTitle();
      if (title.empty()) {
        title = base::UTF8ToUTF16(contents->GetLastCommittedURL().host());
      }
      grip_->SetTitle((active_ ? u"●  " : u"○  ") + title);
    }
  }

  void TitleWasSet(content::NavigationEntry* entry) override { UpdateTitle(); }

  void PrimaryPageChanged(content::Page& page) override {
    // Rebuild after the current navigation notification has unwound.
    if (!IsWebPage(web_contents())) {
      Detach();
      SetVisible(false);
    }
    owner_->ScheduleRefresh();
  }

  void WebContentsDestroyed() override {
    // The tab is already being destroyed. Do not change its visibility.
    presented_ = false;
    web_->SetWebContents(nullptr);
    SetVisible(false);
  }

  raw_ptr<SpatialWorkspaceView> owner_;
  raw_ptr<Grip> grip_;
  raw_ptr<views::WebView> web_;
  raw_ptr<SelectionShield> shield_;
  bool active_;
  bool pinned_ = false;
  bool presented_ = false;
  gfx::Size last_card_size_;
  content::Visibility old_visibility_ = content::Visibility::HIDDEN;
  gfx::Transform original_transform_;
  aura::EventTargetingPolicy original_targeting_ =
      aura::EventTargetingPolicy::kTargetAndDescendants;
};

class SpatialWorkspaceView::StartSurface : public views::View,
                                           public content::WebContentsObserver {
 public:
  StartSurface(SpatialWorkspaceView* owner, content::WebContents* contents)
      : content::WebContentsObserver(contents), owner_(owner) {
    SetPaintToLayer(ui::LAYER_TEXTURED);
    SetBackground(views::CreateSolidBackground(kPanel));
    SetBorder(views::CreateRoundedRectBorder(2, 12, kLight));
    auto title = std::make_unique<views::Label>(u"DARKWOLF");
    title_ = AddChildView(std::move(title));
    title_->SetEnabledColor(kLight);
    auto hint = std::make_unique<views::Label>(u"Enter an address above to open a web panel");
    hint_ = AddChildView(std::move(hint));
    hint_->SetEnabledColor(kText);
  }

  void OnPaint(gfx::Canvas* canvas) override {
    views::View::OnPaint(canvas);
    const float x = (width() - 72) / 2.f;
    const float y = std::max(12.f, height() * .24f);
    DrawMark(canvas, x, y, 6);
  }

  void Layout(PassKey) override {
    const int y = std::max(12, static_cast<int>(height() * .24));
    title_->SetBounds(10, y + 86, std::max(0, width() - 20), 30);
    hint_->SetBounds(10, y + 119, std::max(0, width() - 20), 32);
  }

 private:
  void PrimaryPageChanged(content::Page& page) override {
    owner_->ScheduleRefresh();
  }

  raw_ptr<SpatialWorkspaceView> owner_;
  raw_ptr<views::Label> title_;
  raw_ptr<views::Label> hint_;
};

class SpatialWorkspaceView::ChromeBar : public views::View,
                                        public views::TextfieldController,
                                        public ui::SimpleMenuModel::Delegate {
 public:
  explicit ChromeBar(SpatialWorkspaceView* owner)
      : owner_(owner), menu_(this) {
    SetBackground(views::CreateSolidBackground(kPanel));
    brand_ = AddChildView(std::make_unique<views::Label>(u"DARKWOLF"));
    brand_->SetEnabledColor(kLight);
    back_ = AddButton(u"Back", IDC_BACK);
    forward_ = AddButton(u"Next", IDC_FORWARD);
    reload_ = AddButton(u"Reload", IDC_RELOAD);
    address_ = AddChildView(std::make_unique<views::Textfield>());
    address_->SetPlaceholderText(u"Search or enter an address");
    address_->SetController(this);
    address_->SetAccessibleName(u"Address and search");
    new_tab_ = AddButton(u"+", IDC_NEW_TAB);
    agent_toggle_ = AddChildView(std::make_unique<views::MdTextButton>(
        base::BindRepeating(&SpatialWorkspaceView::ToggleAgentPanel,
                            base::Unretained(owner)),
        u"Agent"));
    menu_button_ = AddChildView(std::make_unique<views::MdTextButton>(
        base::BindRepeating(&ChromeBar::ShowMenu, base::Unretained(this)),
        u"Menu"));
    menu_.AddItem(kShowStandardControls, u"Show standard browser controls");
    menu_.AddSeparator(ui::NORMAL_SEPARATOR);
    menu_.AddItem(IDC_BOOKMARK_THIS_TAB, u"Bookmark this page");
    menu_.AddItem(IDC_SHOW_BOOKMARK_MANAGER, u"Bookmarks");
    menu_.AddItem(IDC_SHOW_HISTORY, u"History");
    menu_.AddItem(IDC_SHOW_DOWNLOADS, u"Downloads");
    menu_.AddItem(IDC_MANAGE_EXTENSIONS, u"Extensions");
    menu_.AddSeparator(ui::NORMAL_SEPARATOR);
    menu_.AddItem(IDC_OPTIONS, u"Settings");
    menu_.AddItem(IDC_CLEAR_BROWSING_DATA, u"Clear browsing data");
  }

  void SetAddress(const std::u16string& address) {
    if (!address_->HasFocus()) {
      address_->SetText(address);
    }
  }

  void FocusAddress() {
    address_->RequestFocus();
    address_->SelectAll(false);
  }

  void OnPaint(gfx::Canvas* canvas) override {
    views::View::OnPaint(canvas);
    DrawMark(canvas, 13, 13, 2);
  }

  void Layout(PassKey) override {
    const int h = height();
    const int pad = 7;
    int x = 43;
    brand_->SetBounds(x, 0, 92, h);
    x += 92 + pad;
    back_->SetBounds(x, 5, 54, std::max(0, h - 10));
    x += 54;
    forward_->SetBounds(x, 5, 54, std::max(0, h - 10));
    x += 54;
    reload_->SetBounds(x, 5, 69, std::max(0, h - 10));
    x += 69 + pad;
    const int tail = 48 + 70 + 68 + pad * 2 + kCaptionWidth;
    address_->SetBounds(x, 7, std::max(0, width() - x - tail),
                        std::max(0, h - 14));
    x = std::max(x, width() - tail + pad);
    new_tab_->SetBounds(x, 5, 43, std::max(0, h - 10));
    agent_toggle_->SetBounds(x + 46, 5, 66, std::max(0, h - 10));
    menu_button_->SetBounds(x + 115, 5, 65, std::max(0, h - 10));
  }

  bool HandleKeyEvent(views::Textfield* sender,
                      const ui::KeyEvent& event) override {
    if (event.type() == ui::EventType::kKeyPressed &&
        event.key_code() == ui::VKEY_RETURN) {
      owner_->PostNavigation(std::u16string(address_->GetText()));
      return true;
    }
    return false;
  }

 private:
  views::MdTextButton* AddButton(const std::u16string& label, int command) {
    return AddChildView(std::make_unique<views::MdTextButton>(
        base::BindRepeating(&SpatialWorkspaceView::PostCommand,
                            base::Unretained(owner_.get()), command),
        label));
  }

  bool IsCommandIdEnabled(int command) const override {
    if (command == kShowStandardControls) {
      return !owner_->standard_controls_callback_.is_null();
    }
    return chrome::IsCommandEnabled(owner_->window_, command);
  }

  void ExecuteCommand(int command, int event_flags) override {
    if (command == kShowStandardControls) {
      if (owner_->standard_controls_callback_) {
        base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
            FROM_HERE, owner_->standard_controls_callback_);
      }
      return;
    }
    owner_->PostCommand(command);
  }

  void ShowMenu() {
    menu_runner_ = std::make_unique<views::MenuRunner>(&menu_,
                                                       views::MenuRunner::NO_FLAGS);
    menu_runner_->RunMenuAt(GetWidget(), nullptr, menu_button_->GetBoundsInScreen(),
                            views::MenuAnchorPosition::kBottomCenter,
                            ui::mojom::MenuSourceType::kMouse);
  }

  raw_ptr<SpatialWorkspaceView> owner_;
  raw_ptr<views::Label> brand_;
  raw_ptr<views::MdTextButton> back_;
  raw_ptr<views::MdTextButton> forward_;
  raw_ptr<views::MdTextButton> reload_;
  raw_ptr<views::Textfield> address_;
  raw_ptr<views::MdTextButton> new_tab_;
  raw_ptr<views::MdTextButton> agent_toggle_;
  raw_ptr<views::MdTextButton> menu_button_;
  ui::SimpleMenuModel menu_;
  std::unique_ptr<views::MenuRunner> menu_runner_;
};

SpatialWorkspaceView::SpatialWorkspaceView(BrowserWindowInterface* window,
                                           SelectCallback select_callback,
                                           NavigateCallback navigate_callback,
                                           base::RepeatingClosure standard_controls_callback)
    : window_(window),
      select_callback_(std::move(select_callback)),
      navigate_callback_(std::move(navigate_callback)),
      standard_controls_callback_(std::move(standard_controls_callback)) {
  chrome_bar_ = AddNativeView(this, std::make_unique<ChromeBar>(this));
  scene_ = AddChildView(std::make_unique<views::View>());
  orbit_bar_ = AddChildView(std::make_unique<views::View>());
  orbit_hint_ = orbit_bar_->AddChildView(std::make_unique<views::Label>(
      u"SPATIAL ORBIT   ·   Drag header or scroll to toss"));
  orbit_hint_->SetEnabledColor(kMuted);
  orbit_group_btn_ = orbit_bar_->AddChildView(std::make_unique<views::MdTextButton>(
      base::BindRepeating(&SpatialWorkspaceView::CycleOrbitGroup,
                          base::Unretained(this)), u"Orbit: All"));
  compare_btn_ = orbit_bar_->AddChildView(std::make_unique<views::MdTextButton>(
      base::BindRepeating(&SpatialWorkspaceView::ToggleCompareMode,
                          base::Unretained(this)), u"Compare"));
  orbit_left_ = orbit_bar_->AddChildView(std::make_unique<views::MdTextButton>(
      base::BindRepeating(&SpatialWorkspaceView::StepOrbit,
                          base::Unretained(this), -1), u"Orbit left"));
  orbit_right_ = orbit_bar_->AddChildView(std::make_unique<views::MdTextButton>(
      base::BindRepeating(&SpatialWorkspaceView::StepOrbit,
                          base::Unretained(this), 1), u"Orbit right"));
}

SpatialWorkspaceView::~SpatialWorkspaceView() {
  DetachTabs();
}

void SpatialWorkspaceView::AttachTabs() {
  DetachTabs();
  auto* strip = window_->GetTabStripModel();
  if (!strip) {
    return;
  }
  if (active_group_) {
    auto* group_model = strip->group_model();
    if (!group_model || !group_model->ContainsTabGroup(*active_group_)) {
      active_group_.reset();
    }
  }
  auto* active = strip->GetActiveWebContents();
  int active_card = 0;
  for (int i = 0; i < strip->count(); ++i) {
    auto* contents = strip->GetWebContentsAt(i);
    if (!IsWebPage(contents)) {
      continue;
    }
    if (active_group_ && strip->GetTabGroupForTab(i) != active_group_) {
      continue;
    }
    if (contents == active) {
      active_card = static_cast<int>(cards_.size());
    }
    auto* card = AddNativeView(scene_,
        std::make_unique<Card>(this, contents, contents == active));
    card->SetPinned(IsPinned(contents));
    cards_.push_back(card);
  }
  if (cards_.size() < 2) {
    compare_mode_ = false;
  }
  const double spacing = kTau / std::max<size_t>(6, cards_.size());
  angle_ = active_card * spacing;
  target_angle_ = angle_;
  if (!IsWebPage(active)) {
    start_ = AddNativeView(scene_, std::make_unique<StartSurface>(this, active));
    angle_ += spacing * .5;
    target_angle_ = angle_;
  }
  chrome_bar_->SetAddress(active ? base::UTF8ToUTF16(active->GetVisibleURL().spec())
                                 : std::u16string());
  PruneAndSyncPins();
  if (agent_panel_) {
    RefreshNativeAgentPanelTabs(agent_panel_);
  }
  UpdateOrbitControls();
  UpdateScene();
}

void SpatialWorkspaceView::RefreshActiveTab() {
  auto* strip = window_->GetTabStripModel();
  if (!strip) return;
  auto* active = strip->GetActiveWebContents();
  size_t active_idx = 0;
  bool found = false;
  for (size_t i = 0; i < cards_.size(); ++i) {
    const bool is_active = cards_[i]->contents() == active;
    cards_[i]->SetActive(is_active);
    if (is_active) {
      active_idx = i;
      found = true;
    }
  }
  chrome_bar_->SetAddress(active ? base::UTF8ToUTF16(active->GetVisibleURL().spec())
                                 : std::u16string());
  if (found && !compare_mode_) {
    const double spacing = kTau / std::max<size_t>(6, cards_.size());
    target_angle_ = active_idx * spacing;
    snapping_ = true;
    velocity_ = 0;
    last_tick_ = base::TimeTicks::Now();
    if (!animation_.IsRunning()) {
      animation_.Start(FROM_HERE, base::Milliseconds(16), this,
                       &SpatialWorkspaceView::Animate);
    }
  }
  UpdateScene();
}

void SpatialWorkspaceView::DetachTabs() {
  weak_factory_.InvalidateWeakPtrs();
  refresh_pending_ = false;
  StopAnimation();
  dragging_ = false;
  for (const auto& card : cards_) {
    card->Detach();
  }
  cards_.clear();
  start_ = nullptr;
  scene_->RemoveAllChildViews();
}

void SpatialWorkspaceView::SetAgentPanel(std::unique_ptr<views::View> panel) {
  if (agent_panel_) {
    RemoveChildViewT(agent_panel_);
    agent_panel_ = nullptr;
  }
  if (panel) {
    agent_panel_ = AddChildView(std::move(panel));
  }
  InvalidateLayout();
}

std::unique_ptr<views::View> SpatialWorkspaceView::TakeAgentPanel() {
  if (!agent_panel_) {
    return nullptr;
  }
  auto panel = RemoveChildViewT(agent_panel_);
  agent_panel_ = nullptr;
  return panel;
}

void SpatialWorkspaceView::FocusAddress() { chrome_bar_->FocusAddress(); }

bool SpatialWorkspaceView::IsWindowDragRegion(const gfx::Point& point) const {
  if (point.y() < 0 || point.y() >= 54 || point.x() < 0 || point.x() >= width()) {
    return false;
  }
  return point.x() < 8 ||
         (point.x() >= width() - kCaptionWidth - 12 &&
          point.x() < width() - kCaptionWidth);
}

void SpatialWorkspaceView::Layout(PassKey) {
  const int bar_height = std::min(54, height());
  const int orbit_height = std::min(48, std::max(0, height() - bar_height));
  chrome_bar_->SetBounds(0, 0, width(), bar_height);
  chrome_bar_->DeprecatedLayoutImmediately();
  const int panel_width =
      (agent_panel_ && agent_panel_visible_) ? std::min(360, width() / 3) : 0;
  const int scene_width = std::max(0, width() - panel_width);
  scene_->SetBounds(0, bar_height, scene_width,
                    std::max(0, height() - bar_height - orbit_height));
  orbit_bar_->SetBounds(0, height() - orbit_height, scene_width, orbit_height);
  const int right_controls = 94 + 92 + 86 + 116 + 24;
  orbit_hint_->SetBounds(12, 0, std::max(0, scene_width - right_controls - 16),
                         orbit_height);
  int bx = std::max(12, scene_width - right_controls);
  orbit_group_btn_->SetBounds(bx, 5, 112, std::max(0, orbit_height - 10));
  bx += 116;
  compare_btn_->SetBounds(bx, 5, 82, std::max(0, orbit_height - 10));
  bx += 86;
  orbit_left_->SetBounds(bx, 5, 90, std::max(0, orbit_height - 10));
  bx += 94;
  orbit_right_->SetBounds(bx, 5, 92, std::max(0, orbit_height - 10));
  if (agent_panel_) {
    agent_panel_->SetVisible(agent_panel_visible_);
    if (agent_panel_visible_) {
      agent_panel_->SetBounds(width() - panel_width, bar_height, panel_width,
                              std::max(0, height() - bar_height));
    }
  }
  UpdateScene();
}

void SpatialWorkspaceView::OnPaint(gfx::Canvas* canvas) {
  views::View::OnPaint(canvas);
  canvas->DrawColor(kBackground);
  const int top = std::min(54, height());
  const float horizon = top + (height() - top) * .30f;
  const float center = width() * .5f;
  const SkColor grid = SkColorSetRGB(23, 48, 54);
  for (int i = -10; i <= 10; ++i) {
    const float x = center + i * width() * .065f;
    canvas->DrawLine(gfx::PointF(center + i * width() * .018f, horizon),
                     gfx::PointF(x, height()), grid);
    canvas->DrawLine(gfx::PointF(center + i * width() * .065f, top),
                     gfx::PointF(center + i * width() * .018f, horizon), grid);
  }
  for (int i = 1; i <= 12; ++i) {
    const float t = i / 12.f;
    const float y = horizon + (height() - horizon) * t * t;
    canvas->DrawLine(gfx::PointF(0, y), gfx::PointF(width(), y), grid);
  }
  canvas->DrawLine(gfx::PointF(0, horizon), gfx::PointF(width(), horizon), kEdge);

  // Spatial Context Tether: draw glowing connectors from pinned cards to the Agent panel.
  if (agent_panel_ && agent_panel_visible_ && scene_) {
    const float target_x = static_cast<float>(agent_panel_->x());
    float target_y = static_cast<float>(agent_panel_->y()) + 140.f;
    for (const auto& card : cards_) {
      if (!card->GetVisible() || !card->pinned()) continue;
      const gfx::Rect b = card->bounds();
      const float sx = static_cast<float>(scene_->x() + b.right());
      const float sy = static_cast<float>(scene_->y() + b.y() + 20);
      canvas->DrawLine(gfx::PointF(sx, sy), gfx::PointF(target_x, target_y), kLight);
      target_y += 28.f;
    }
  }
}

bool SpatialWorkspaceView::OnMouseWheel(const ui::MouseWheelEvent& event) {
  if (compare_mode_ || cards_.size() < 2) {
    return false;
  }
  const int delta_px = event.x_offset() != 0 ? event.x_offset() : event.y_offset();
  if (delta_px == 0) {
    return false;
  }
  StopAnimation();
  angle_ -= delta_px / 320.0;
  velocity_ = std::clamp(-delta_px / 90.0, -5.0, 5.0);
  last_tick_ = base::TimeTicks::Now();
  animation_.Start(FROM_HERE, base::Milliseconds(16), this,
                   &SpatialWorkspaceView::Animate);
  UpdateScene();
  return true;
}

bool SpatialWorkspaceView::OnKeyPressed(const ui::KeyEvent& event) {
  if (event.IsAltDown() && event.key_code() == ui::VKEY_LEFT) {
    StepOrbit(-1);
    return true;
  }
  if (event.IsAltDown() && event.key_code() == ui::VKEY_RIGHT) {
    StepOrbit(1);
    return true;
  }
  return false;
}

void SpatialWorkspaceView::UpdateScene() {
  if (!scene_) {
    return;
  }
  const int w = scene_->width();
  const int h = scene_->height();
  if (w <= 0 || h <= 0) {
    return;
  }
  if (compare_mode_ && cards_.size() >= 2) {
    // Comparison Stage: flatten 2 pinned (or active + neighbor) cards 50/50.
    std::vector<Card*> pair;
    for (const auto& card : cards_) {
      if (card->pinned() && pair.size() < 2) pair.push_back(card);
    }
    for (const auto& card : cards_) {
      if (pair.size() >= 2) break;
      if (std::find(pair.begin(), pair.end(), card.get()) == pair.end()) {
        pair.push_back(card);
      }
    }
    const int gap = 12;
    const int pad = 12;
    const int cw = std::max(1, (w - pad * 2 - gap) / 2);
    const int ch = std::max(1, h - pad * 2);
    for (const auto& card : cards_) {
      const auto it = std::find(pair.begin(), pair.end(), card.get());
      const bool show = it != pair.end();
      card->Present(show);
      if (show) {
        const int idx = static_cast<int>(it - pair.begin());
        card->SetBounds(pad + idx * (cw + gap), pad, cw, ch);
        card->SetTransform(gfx::Transform());
        card->UpdateNativeTransform(true, true);
      }
    }
    SchedulePaint();
    return;
  }
  const int cw = std::max(1, static_cast<int>(w * .66));
  const int ch = std::max(1, static_cast<int>(h * .68));
  const double spacing = kTau / std::max<size_t>(6, cards_.size());
  std::vector<std::pair<double, Card*>> ordered;
  for (size_t i = 0; i < cards_.size(); ++i) {
    const double a = std::remainder(i * spacing - angle_, kTau);
    ordered.emplace_back(std::cos(a), cards_[i]);
  }
  std::sort(ordered.begin(), ordered.end(),
            [](const auto& a, const auto& b) { return a.first < b.first; });
  size_t visible = 0;
  for (auto it = ordered.rbegin(); it != ordered.rend(); ++it) {
    const bool show = (visible == 0 || it->first > -.15) && visible < kMaxVisibleCards;
    it->second->Present(show);
    if (show) {
      ++visible;
    }
  }
  for (size_t n = 0; n < ordered.size(); ++n) {
    auto* card = ordered[n].second;
    if (!card->GetVisible()) {
      continue;
    }
    const auto found = std::find_if(cards_.begin(), cards_.end(),
        [card](const auto& candidate) { return candidate == card; });
    const double a = (found - cards_.begin()) * spacing - angle_;
    const double depth = std::max(0., std::cos(a));
    const int cx = static_cast<int>(w * .5 + std::sin(a) * w * .32);
    const int cy = static_cast<int>(h * .51 - (1. - depth) * h * .18);
    card->SetBounds(cx - cw / 2, cy - ch / 2, cw, ch);
    gfx::Transform transform;
    transform.Translate(cw / 2.f, ch / 2.f);
    transform.ApplyPerspectiveDepth(1100);
    transform.RotateAboutYAxis(std::sin(a) * 27.);
    const float scale = static_cast<float>(.62 + .38 * depth);
    transform.Scale(scale);
    transform.Translate(-cw / 2.f, -ch / 2.f);
    card->SetTransform(transform);
    scene_->ReorderChildView(card, n);
    card->UpdateNativeTransform(std::abs(std::remainder(a, kTau)) < .001);
  }
  if (start_) {
    start_->SetBounds((w - cw) / 2, (h - ch) / 2, cw, ch);
    start_->DeprecatedLayoutImmediately();
    scene_->ReorderChildView(start_, scene_->children().size());
  }
  SchedulePaint();
}

void SpatialWorkspaceView::CloseCard(Card* card) {
  if (!card || !card->contents()) return;
  auto* strip = window_->GetTabStripModel();
  if (!strip) return;
  const int index = strip->GetIndexOfWebContents(card->contents());
  if (index >= 0) {
    strip->CloseWebContentsAt(index, TabCloseTypes::CLOSE_USER_GESTURE);
  }
}

void SpatialWorkspaceView::TogglePin(Card* card) {
  if (!card || !card->contents()) return;
  auto* contents = card->contents();
  auto it = std::find_if(pinned_.begin(), pinned_.end(),
      [contents](const auto& ptr) { return ptr.get() == contents; });
  if (it != pinned_.end()) {
    pinned_.erase(it);
  } else {
    if (pinned_.size() >= 2) {
      pinned_.erase(pinned_.begin());
    }
    pinned_.push_back(contents->GetWeakPtr());
  }
  PruneAndSyncPins();
  SchedulePaint();
}

bool SpatialWorkspaceView::IsPinned(content::WebContents* contents) const {
  return std::any_of(pinned_.begin(), pinned_.end(),
      [contents](const auto& ptr) { return ptr.get() == contents; });
}

void SpatialWorkspaceView::PruneAndSyncPins() {
  std::erase_if(pinned_, [](const auto& ptr) { return !ptr; });
  std::vector<content::WebContents*> live;
  for (const auto& ptr : pinned_) {
    if (ptr) live.push_back(ptr.get());
  }
  for (const auto& card : cards_) {
    card->SetPinned(IsPinned(card->contents()));
  }
  if (agent_panel_) {
    SyncNativeAgentPanelPins(agent_panel_, live);
  }
}

void SpatialWorkspaceView::ToggleCompareMode() {
  if (cards_.size() < 2) {
    compare_mode_ = false;
  } else {
    compare_mode_ = !compare_mode_;
  }
  StopAnimation();
  UpdateOrbitControls();
  UpdateScene();
}

void SpatialWorkspaceView::CycleOrbitGroup() {
  auto* strip = window_->GetTabStripModel();
  auto* group_model = strip ? strip->group_model() : nullptr;
  if (!group_model) {
    active_group_.reset();
    return;
  }
  const auto groups = group_model->ListTabGroups();
  if (groups.empty()) {
    active_group_.reset();
  } else if (!active_group_) {
    active_group_ = groups.front();
  } else {
    const auto it = std::find(groups.begin(), groups.end(), *active_group_);
    if (it == groups.end() || std::next(it) == groups.end()) {
      active_group_.reset();
    } else {
      active_group_ = *std::next(it);
    }
  }
  AttachTabs();
}

void SpatialWorkspaceView::ToggleAgentPanel() {
  agent_panel_visible_ = !agent_panel_visible_;
  InvalidateLayout();
}

void SpatialWorkspaceView::UpdateOrbitControls() {
  std::u16string group_label = u"Orbit: All";
  if (active_group_) {
    auto* strip = window_->GetTabStripModel();
    auto* group_model = strip ? strip->group_model() : nullptr;
    if (group_model && group_model->ContainsTabGroup(*active_group_)) {
      auto title = group_model->GetTabGroup(*active_group_)->visual_data()->title();
      group_label = u"Orbit: " + (title.empty() ? u"Group" : title);
    }
  }
  orbit_group_btn_->SetText(group_label);
  compare_btn_->SetEnabled(cards_.size() >= 2);
  compare_btn_->SetText(compare_mode_ ? u"3D Orbit" : u"Compare");
  if (compare_mode_) {
    orbit_hint_->SetText(u"COMPARISON STAGE   ·   Side-by-side active");
  } else if (cards_.size() > kMaxVisibleCards) {
    orbit_hint_->SetText(u"SPATIAL ORBIT   ·   Showing 5 of " +
                         base::NumberToString16(cards_.size()) +
                         u" tabs   ·   Drag or scroll");
  } else {
    orbit_hint_->SetText(u"SPATIAL ORBIT   ·   Drag header or scroll to toss");
  }
}

void SpatialWorkspaceView::Select(Card* card) {
  if (!card || !card->contents()) {
    return;
  }
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&SpatialWorkspaceView::CompleteSelection,
                                weak_factory_.GetWeakPtr(),
                                card->contents()->GetWeakPtr()));
}

void SpatialWorkspaceView::CompleteSelection(
    base::WeakPtr<content::WebContents> contents) {
  if (!contents) {
    return;
  }
  select_callback_.Run(contents.get());
}

void SpatialWorkspaceView::ScheduleRefresh() {
  if (refresh_pending_) {
    return;
  }
  refresh_pending_ = true;
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&SpatialWorkspaceView::Refresh,
                                weak_factory_.GetWeakPtr()));
}

void SpatialWorkspaceView::Refresh() { AttachTabs(); }

void SpatialWorkspaceView::PostCommand(int command) {
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&SpatialWorkspaceView::RunCommand,
                                weak_factory_.GetWeakPtr(), command));
}

void SpatialWorkspaceView::RunCommand(int command) {
  chrome::ExecuteCommand(window_, command);
}

void SpatialWorkspaceView::PostNavigation(std::u16string text) {
  if (text.empty()) {
    return;
  }
  auto callback = navigate_callback_;
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(callback, std::move(text)));
}

void SpatialWorkspaceView::BeginDrag(const gfx::PointF& root_location) {
  StopAnimation();
  dragging_ = true;
  drag_moved_ = false;
  last_pointer_ = root_location;
  last_tick_ = base::TimeTicks::Now();
}

void SpatialWorkspaceView::ContinueDrag(const gfx::PointF& root_location) {
  if (!dragging_) {
    return;
  }
  drag_moved_ = true;
  const auto now = base::TimeTicks::Now();
  const double dt = std::max(.008, (now - last_tick_).InSecondsF());
  const double delta = (root_location.x() - last_pointer_.x()) / 230.;
  angle_ -= delta;
  velocity_ = std::clamp(-delta / dt, -7., 7.);
  last_pointer_ = root_location;
  last_tick_ = now;
  UpdateScene();
}

void SpatialWorkspaceView::EndDrag(const gfx::PointF& root_location) {
  if (!dragging_) {
    return;
  }
  dragging_ = false;
  if ((base::TimeTicks::Now() - last_tick_) > base::Milliseconds(120)) {
    velocity_ = 0;
  }
  if (std::abs(velocity_) > .12) {
    last_tick_ = base::TimeTicks::Now();
    animation_.Start(FROM_HERE, base::Milliseconds(16), this,
                     &SpatialWorkspaceView::Animate);
  } else if (drag_moved_) {
    SnapToNearestCard();
  }
}

void SpatialWorkspaceView::StepOrbit(int direction) {
  StopAnimation();
  if (cards_.empty()) {
    return;
  }
  const int count = static_cast<int>(cards_.size());
  const int index = (static_cast<int>(NearestCardIndex()) + direction + count) % count;
  Select(cards_[index]);
}

size_t SpatialWorkspaceView::NearestCardIndex() const {
  const double spacing = kTau / std::max<size_t>(6, cards_.size());
  size_t nearest = 0;
  double distance = kTau;
  for (size_t i = 0; i < cards_.size(); ++i) {
    const double current = std::abs(std::remainder(i * spacing - angle_, kTau));
    if (current < distance) {
      nearest = i;
      distance = current;
    }
  }
  return nearest;
}

void SpatialWorkspaceView::SnapToNearestCard() {
  if (!cards_.empty()) {
    Select(cards_[NearestCardIndex()]);
  }
}

void SpatialWorkspaceView::Animate() {
  const auto now = base::TimeTicks::Now();
  const double dt = std::min(.05, (now - last_tick_).InSecondsF());
  last_tick_ = now;
  if (snapping_) {
    const double diff = std::remainder(target_angle_ - angle_, kTau);
    if (std::abs(diff) < .004) {
      angle_ = target_angle_;
      StopAnimation();
    } else {
      angle_ += diff * std::min(1.0, 12.0 * dt);
    }
    UpdateScene();
    return;
  }
  angle_ += velocity_ * dt;
  velocity_ *= std::exp(-3.8 * dt);
  UpdateScene();
  if (std::abs(velocity_) < .08) {
    StopAnimation();
    SnapToNearestCard();
  }
}

void SpatialWorkspaceView::StopAnimation() {
  animation_.Stop();
  velocity_ = 0;
  snapping_ = false;
}

BEGIN_METADATA(SpatialWorkspaceView)
END_METADATA

}  // namespace darkwolf
