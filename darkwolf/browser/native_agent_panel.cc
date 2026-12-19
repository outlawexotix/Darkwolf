#include "darkwolf/browser/native_agent_panel.h"

#include <algorithm>
#include <cstdint>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "base/check.h"
#include "base/files/file_path.h"
#include "base/feature_list.h"
#include "base/functional/bind.h"
#include "base/json/json_reader.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/string_util.h"
#include "base/strings/utf_string_conversions.h"
#include "base/timer/timer.h"
#include "chrome/browser/platform_util.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "content/public/browser/browser_context.h"
#include "content/public/browser/browser_accessibility_state.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/page_navigator.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/scoped_accessibility_mode.h"
#include "content/public/browser/storage_partition.h"
#include "content/public/browser/weak_document_ptr.h"
#include "content/public/browser/web_contents.h"
#include "darkwolf/browser/agent_credentials.h"
#include "darkwolf/browser/agent_endpoints.h"
#include "darkwolf/browser/agent_pairing.h"
#include "darkwolf/browser/agent_session.h"
#include "darkwolf/browser/agent_oauth.h"
#include "darkwolf/browser/chatgpt_models.h"
#include "darkwolf/browser/feature_flags.h"
#include "third_party/skia/include/core/SkColor.h"
#include "services/network/public/cpp/shared_url_loader_factory.h"
#include "ui/color/color_id.h"
#include "ui/accessibility/ax_enums.mojom.h"
#include "ui/accessibility/ax_action_data.h"
#include "ui/accessibility/ax_mode.h"
#include "ui/accessibility/ax_node.h"
#include "ui/accessibility/ax_tree_manager.h"
#include "ui/gfx/canvas.h"
#include "ui/gfx/font_list.h"
#include "ui/base/models/combobox_model.h"
#include "ui/base/page_transition_types.h"
#include "ui/base/window_open_disposition.h"
#include "ui/base/ime/text_input_type.h"
#include "ui/gfx/geometry/insets.h"
#include "ui/gfx/geometry/size.h"
#include "ui/native_theme/native_theme.h"
#include "ui/views/background.h"
#include "ui/views/accessibility/view_accessibility.h"
#include "ui/views/border.h"
#include "ui/views/controls/button/checkbox.h"
#include "ui/views/controls/button/md_text_button.h"
#include "ui/views/controls/combobox/combobox.h"
#include "ui/views/controls/label.h"
#include "ui/views/controls/scroll_view.h"
#include "ui/views/controls/textarea/textarea.h"
#include "ui/views/controls/textfield/textfield.h"
#include "ui/views/layout/box_layout.h"
#include "ui/views/view.h"
#include "third_party/blink/public/mojom/frame/find_in_page.mojom.h"
#include "url/gurl.h"
#include "url/origin.h"

namespace darkwolf {
namespace {

constexpr SkColor kBackground = SkColorSetRGB(9, 15, 24);
constexpr SkColor kPanel = SkColorSetRGB(18, 30, 41);
constexpr SkColor kEdge = SkColorSetRGB(49, 110, 107);
constexpr SkColor kAccent = SkColorSetRGB(112, 230, 194);
constexpr SkColor kText = SkColorSetRGB(230, 244, 241);
constexpr SkColor kMuted = SkColorSetRGB(144, 171, 176);

bool UseSystemContrast(const views::View& view) {
  return view.GetNativeTheme()->forced_colors() !=
         ui::ColorProviderKey::ForcedColors::kNone;
}

std::unique_ptr<views::Label> MakeLabel(std::u16string_view text = {}) {
  auto label = std::make_unique<views::Label>(text);
  label->SetBackgroundColor(kPanel);
  label->SetEnabledColor(kText);
  label->SetHorizontalAlignment(gfx::ALIGN_LEFT);
  return label;
}

template <typename T>
class DarkField : public T {
 public:
  DarkField() {
    this->SetBackgroundColor(kBackground);
    this->SetBorder(views::CreatePaddedBorder(
        views::CreateRoundedRectBorder(1, 7, kEdge), gfx::Insets::VH(4, 7)));
  }

  void OnThemeChanged() override {
    T::OnThemeChanged();
    if (UseSystemContrast(*this)) {
      this->SetBackgroundColor(std::nullopt);
      this->SetBorder(views::CreatePaddedBorder(
          views::CreateRoundedRectBorder(1, 7, ui::kColorFocusableBorderUnfocused),
          gfx::Insets::VH(4, 7)));
      return;
    }
    this->SetBackgroundColor(kBackground);
    this->SetBorder(views::CreatePaddedBorder(
        views::CreateRoundedRectBorder(1, 7, kEdge), gfx::Insets::VH(4, 7)));
    this->SetColor(kText);
  }
};

// The native combobox still handles selection, keyboard input and accessibility.
class DarkCombobox : public views::Combobox {
 public:
  DarkCombobox() = default;
  explicit DarkCombobox(std::unique_ptr<ui::ComboboxModel> model)
      : views::Combobox(std::move(model)) {}

  void OnPaint(gfx::Canvas* canvas) override {
    if (UseSystemContrast(*this)) {
      views::Combobox::OnPaint(canvas);
      return;
    }
    // Retain the native focus ring and menu while painting the closed control.
    OnPaintBackground(canvas);
    OnPaintBorder(canvas);
    const auto index = GetSelectedIndex();
    if (index && GetModel() && *index < GetModel()->GetItemCount()) {
      gfx::Rect text_bounds(10, 0, std::max(0, width() - 36), height());
      canvas->DrawStringRectWithFlags(GetModel()->GetItemAt(*index), GetFontList(),
          GetEnabledInViewsSubtree() ? kText : kMuted, text_bounds,
          gfx::Canvas::TEXT_ALIGN_LEFT);
    }
    const int x = width() - 17;
    const int y = height() / 2;
    canvas->DrawLine(gfx::Point(x - 4, y - 2), gfx::Point(x, y + 2), kAccent);
    canvas->DrawLine(gfx::Point(x, y + 2), gfx::Point(x + 4, y - 2), kAccent);
  }

  void OnThemeChanged() override {
    views::Combobox::OnThemeChanged();
    if (UseSystemContrast(*this)) {
      SetBackgroundColorId(ui::kColorComboboxBackground);
      SetBorder(views::CreateRoundedRectBorder(1, 7,
                                               ui::kColorComboboxContainerOutline));
      return;
    }
    SetBackground(views::CreateRoundedRectBackground(kBackground, 7));
    SetBorder(views::CreateRoundedRectBorder(1, 7, kEdge));
  }
};

// AddChildView uses the public Views metadata of the base control types.
std::unique_ptr<views::Textfield> MakeField() {
  return std::make_unique<DarkField<views::Textfield>>();
}

std::unique_ptr<views::Textarea> MakeTextArea() {
  return std::make_unique<DarkField<views::Textarea>>();
}

std::unique_ptr<views::Combobox> MakeCombo(
    std::unique_ptr<ui::ComboboxModel> model = nullptr) {
  if (model) return std::make_unique<DarkCombobox>(std::move(model));
  return std::make_unique<DarkCombobox>();
}

std::unique_ptr<views::MdTextButton> MakeButton(
    base::RepeatingClosure callback, std::u16string_view text, bool primary = false) {
  auto button = std::make_unique<views::MdTextButton>(std::move(callback), text);
  button->SetBgColorOverride(primary ? kAccent : kPanel);
  button->SetStrokeColorOverride(primary ? kAccent : kEdge);
  button->SetEnabledTextColors(primary ? kBackground : kText);
  button->SetCornerRadius(8);
  return button;
}

class StringListModel : public ui::ComboboxModel {
 public:
  explicit StringListModel(std::vector<std::u16string> items)
      : items_(std::move(items)) {}
  size_t GetItemCount() const override { return items_.size(); }
  std::u16string GetItemAt(size_t index) const override { return items_[index]; }

 private:
  std::vector<std::u16string> items_;
};

std::unique_ptr<ui::ComboboxModel> Strings(std::vector<std::u16string> items) {
  return std::make_unique<StringListModel>(std::move(items));
}

std::string Text(views::Textfield* field) {
  auto text = base::UTF16ToUTF8(field->GetText());
  return std::string(base::TrimWhitespaceASCII(text, base::TRIM_ALL));
}

// Reject invisible controls and directional overrides in action review fields.
bool IsReviewTextSafe(std::string_view text) {
  if (!base::IsStringUTF8(text)) return false;
  for (char16_t c : base::UTF8ToUTF16(text)) {
    if (c < 0x20 || (c >= 0x7f && c <= 0x9f) || c == 0x00ad || c == 0x061c ||
        (c >= 0x200b && c <= 0x200f) || (c >= 0x2028 && c <= 0x202e) ||
        (c >= 0x2060 && c <= 0x206f) || c == 0xfeff) return false;
  }
  return true;
}

// All interaction stays in browser-owned Views. The session independently
// revalidates the exact documents and active window before every operation.
class NativeAgentPanel : public views::View {
 public:
  explicit NativeAgentPanel(BrowserWindowInterface& window)
      : window_(window.GetWeakPtr()), session_(window), pairing_(window) {
    session_.SetStatusCallback(base::BindRepeating(
        &NativeAgentPanel::OnSessionStatus, weak_factory_.GetWeakPtr()));
    SetBackground(views::CreateSolidBackground(kBackground));
    GetViewAccessibility().SetRole(ax::mojom::Role::kPane);
    SetAccessibleName(u"Darkwolf Agent");
    SetLayoutManager(std::make_unique<views::BoxLayout>(
        views::BoxLayout::Orientation::kVertical))->SetDefaultFlex(1);
    auto* scroll = AddChildView(std::make_unique<views::ScrollView>());
    scroll->SetBackground(views::CreateSolidBackground(kBackground));
    // Bounded scrolling sizes the contents to the available width and their
    // preferred height. The panel's flex layout supplies the viewport height.
    scroll->ClipHeightTo(0, 0);
    auto content = std::make_unique<views::View>();
    content->SetLayoutManager(std::make_unique<views::BoxLayout>(
        views::BoxLayout::Orientation::kVertical, gfx::Insets(16), 10));
    content->SetBackground(views::CreateSolidBackground(kPanel));
    content->SetBorder(views::CreateRoundedRectBorder(1, 10, kEdge));
    auto* root = scroll->SetContents(std::move(content));

    auto* heading = root->AddChildView(MakeLabel(u"Darkwolf Agent"));
    heading->SetEnabledColor(kAccent);
    heading->SetFontList(heading->font_list().Derive(5, gfx::Font::NORMAL,
                                                    gfx::Font::Weight::MEDIUM));
    auto* intro = root->AddChildView(MakeLabel(
        u"Ask your chosen provider. Add web pages only when you want to share them."));
    intro->SetMultiLine(true);
    intro->SetEnabledColor(kMuted);
    config_ = root->AddChildView(std::make_unique<views::View>());
    config_->SetLayoutManager(std::make_unique<views::BoxLayout>(
        views::BoxLayout::Orientation::kVertical, gfx::Insets(), 8));
    config_->AddChildView(MakeLabel(u"Provider"));
    provider_ = config_->AddChildView(MakeCombo(
        Strings({u"OpenAI", u"Gemini", u"Anthropic", u"OpenAI-compatible",
                 u"ChatGPT subscription", u"Gemini (Google sign-in)"})));
    provider_->SetCallback(base::BindRepeating(&NativeAgentPanel::ProviderChanged,
                                               base::Unretained(this)));
    provider_->SetTooltipTextAndAccessibleName(u"Agent provider");
    config_->AddChildView(MakeLabel(u"Model"));
    model_ = config_->AddChildView(MakeField());
    model_->SetPlaceholderText(u"Provider model name");
    model_->SetAccessibleName(u"Provider model name");
    chatgpt_model_ = config_->AddChildView(MakeCombo());
    chatgpt_model_->SetTooltipTextAndAccessibleName(u"ChatGPT model");
    reload_models_ = config_->AddChildView(MakeButton(base::BindRepeating(
        &NativeAgentPanel::LoadChatGptModels, base::Unretained(this)), u"Reload ChatGPT models"));
    endpoint_label_ = config_->AddChildView(MakeLabel(u"Endpoint"));
    endpoint_ = config_->AddChildView(MakeField());
    endpoint_->SetAccessibleName(u"Provider endpoint");
    local_preset_label_ = config_->AddChildView(MakeLabel(u"Local runtime preset"));
    local_preset_ = config_->AddChildView(MakeCombo(Strings({
        u"Custom endpoint",
        u"Ollama (127.0.0.1:11434)",
        u"LM Studio (127.0.0.1:1234)",
        u"Foundry Local (127.0.0.1:5272)",
    })));
    local_preset_->SetCallback(base::BindRepeating(
        &NativeAgentPanel::LocalPresetChanged, base::Unretained(this)));
    local_preset_->SetTooltipTextAndAccessibleName(u"Local runtime preset");
    key_label_ = config_->AddChildView(MakeLabel(u"API key"));
    key_ = config_->AddChildView(MakeField());
    key_->SetTextInputType(ui::TEXT_INPUT_TYPE_PASSWORD);
    key_->SetPlaceholderText(u"Enter API key");
    key_->SetAccessibleName(u"Provider API key");
    saved_ = config_->AddChildView(std::make_unique<views::Checkbox>(
        u"Use saved key"));
    saved_->SetEnabledTextColors(kText);
    keys_ = config_->AddChildView(std::make_unique<views::View>());
    auto* keys = keys_.get();
    keys->SetLayoutManager(std::make_unique<views::BoxLayout>(
        views::BoxLayout::Orientation::kHorizontal, gfx::Insets(), 6));
    keys->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::SaveKey, base::Unretained(this)),
        u"Save key"));
    keys->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::DeleteKey, base::Unretained(this)),
        u"Remove saved key"));
    subscription_ = config_->AddChildView(std::make_unique<views::View>());
    subscription_->SetLayoutManager(std::make_unique<views::BoxLayout>(
        views::BoxLayout::Orientation::kVertical, gfx::Insets(), 6));
    subscription_status_ = subscription_->AddChildView(MakeLabel());
    subscription_status_->SetMultiLine(true);
    account_ = subscription_->AddChildView(MakeCombo());
    account_->SetTooltipTextAndAccessibleName(u"ChatGPT account");
    account_->SetCallback(base::BindRepeating(&NativeAgentPanel::AccountChanged,
                                              base::Unretained(this)));
    google_config_ = subscription_->AddChildView(MakeField());
    google_config_->SetPlaceholderText(u"Absolute path to Google Desktop OAuth JSON");
    google_config_->SetAccessibleName(u"Google Desktop OAuth client JSON path");
    google_help_ = subscription_->AddChildView(MakeLabel(
        u"Google sign-in uses your Cloud project and its API quota or billing."));
    google_help_->SetMultiLine(true);
    subscription_button_ = subscription_->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::ToggleSubscription,
                            base::Unretained(this)), u"Sign in with ChatGPT", true));
    manage_usage_ = subscription_->AddChildView(MakeButton(base::BindRepeating([] {
      platform_util::OpenExternal(GURL("https://chatgpt.com/settings/usage"));
    }), u"Manage ChatGPT usage"));
    config_->AddChildView(MakeLabel(u"Context page (optional)"));
    first_ = config_->AddChildView(MakeCombo());
    first_->SetTooltipTextAndAccessibleName(u"Context page");
    config_->AddChildView(MakeLabel(u"Second page (optional)"));
    second_ = config_->AddChildView(MakeCombo());
    second_->SetTooltipTextAndAccessibleName(u"Second context page");
    config_->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::Refresh, base::Unretained(this)),
        u"Refresh tabs"));
    config_->AddChildView(MakeLabel(u"Task"));
    prompt_ = config_->AddChildView(MakeTextArea());
    prompt_->SetPlaceholderText(u"Ask the agent or describe a task");
    prompt_->SetAccessibleName(u"Agent task");
    prompt_->SetPreferredSize(gfx::Size(280, 90));
    continue_ = config_->AddChildView(std::make_unique<views::Checkbox>(
        u"Include conversation history"));
    continue_->SetEnabledTextColors(kText);
    continue_->SetEnabled(false);
    redact_pii_ = config_->AddChildView(std::make_unique<views::Checkbox>(
        u"Redact detected PII/secrets before sending"));
    redact_pii_->SetEnabledTextColors(kText);
    redact_pii_->SetChecked(true);
    if (base::FeatureList::IsEnabled(kAgentActions)) {
      allow_actions_ = config_->AddChildView(std::make_unique<views::Checkbox>(
          u"Allow action proposals for selected pages"));
      allow_actions_->SetEnabledTextColors(kText);
      allow_actions_->SetChecked(false);
    }
    config_->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::Prepare, base::Unretained(this)),
        u"Prepare review", true));

    // Native MCP pairing controls (Antigravity & local MCP clients).
    auto* mcp_row = config_->AddChildView(std::make_unique<views::View>());
    mcp_row->SetLayoutManager(std::make_unique<views::BoxLayout>(
        views::BoxLayout::Orientation::kHorizontal, gfx::Insets(), 6));
    mcp_pair_btn_ = mcp_row->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::ToggleMcpPairing,
                            base::Unretained(this)),
        u"Pair MCP (Antigravity)"));
    mcp_descriptor_ = config_->AddChildView(MakeTextArea());
    mcp_descriptor_->SetReadOnly(true);
    mcp_descriptor_->SetAccessibleName(u"MCP pairing descriptor");
    mcp_descriptor_->SetPreferredSize(gfx::Size(280, 62));
    mcp_descriptor_->SetVisible(false);
    mcp_proposal_box_ = config_->AddChildView(std::make_unique<views::View>());
    mcp_proposal_box_->SetLayoutManager(std::make_unique<views::BoxLayout>(
        views::BoxLayout::Orientation::kVertical, gfx::Insets(), 6));
    mcp_proposal_text_ = mcp_proposal_box_->AddChildView(MakeTextArea());
    mcp_proposal_text_->SetReadOnly(true);
    mcp_proposal_text_->SetAccessibleName(u"Incoming MCP proposal");
    mcp_proposal_text_->SetPreferredSize(gfx::Size(280, 68));
    auto* mcp_actions = mcp_proposal_box_->AddChildView(std::make_unique<views::View>());
    mcp_actions->SetLayoutManager(std::make_unique<views::BoxLayout>(
        views::BoxLayout::Orientation::kHorizontal, gfx::Insets(), 6));
    mcp_actions->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::AcceptMcpProposal,
                            base::Unretained(this)),
        u"Copy to draft", true));
    mcp_actions->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::DeclineMcpProposal,
                            base::Unretained(this)),
        u"Decline"));
    mcp_proposal_box_->SetVisible(false);
    status_ = root->AddChildView(MakeLabel());
    status_->SetMultiLine(true);
    status_->SetEnabledColor(kAccent);
    review_ = root->AddChildView(std::make_unique<views::View>());
    review_->SetLayoutManager(std::make_unique<views::BoxLayout>(
        views::BoxLayout::Orientation::kVertical, gfx::Insets(), 6));
    destination_ = review_->AddChildView(MakeTextArea());
    destination_->SetReadOnly(true);
    destination_->SetAccessibleName(u"Request destination");
    destination_->SetPreferredSize(gfx::Size(280, 54));
    outbound_ = review_->AddChildView(MakeTextArea());
    outbound_->SetReadOnly(true);
    outbound_->SetAccessibleName(u"Exact outgoing request");
    outbound_->SetPreferredSize(gfx::Size(280, 190));
    auto* actions = review_->AddChildView(std::make_unique<views::View>());
    actions->SetLayoutManager(std::make_unique<views::BoxLayout>(
        views::BoxLayout::Orientation::kHorizontal, gfx::Insets(), 6));
    actions->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::Approve, base::Unretained(this)),
        u"Send request", true));
    cancel_ = root->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::Cancel, base::Unretained(this)),
        u"Cancel"));
    result_ = root->AddChildView(MakeTextArea());
    result_->SetReadOnly(true);
    result_->SetAccessibleName(u"Agent response");
    result_->SetPreferredSize(gfx::Size(280, 190));
    if (base::FeatureList::IsEnabled(kAgentCitations)) {
      source_box_ = root->AddChildView(std::make_unique<views::View>());
      source_box_->SetLayoutManager(std::make_unique<views::BoxLayout>(
          views::BoxLayout::Orientation::kVertical, gfx::Insets(), 6));
      source_box_->AddChildView(MakeLabel(u"Sources for this response"));
      source_combo_ = source_box_->AddChildView(MakeCombo());
      source_combo_->SetTooltipTextAndAccessibleName(u"Response source");
      source_combo_->SetCallback(base::BindRepeating(
          &NativeAgentPanel::UpdateSourcePreview, base::Unretained(this)));
      source_preview_ = source_box_->AddChildView(MakeTextArea());
      source_preview_->SetReadOnly(true);
      source_preview_->SetAccessibleName(u"Reviewed source excerpt");
      source_preview_->SetPreferredSize(gfx::Size(280, 95));
      source_box_->AddChildView(MakeButton(base::BindRepeating(
          &NativeAgentPanel::OpenSource, base::Unretained(this)), u"Go to source passage"));
      source_box_->SetVisible(false);
    }
    if (base::FeatureList::IsEnabled(kAgentActions)) {
      action_box_ = root->AddChildView(std::make_unique<views::View>());
      action_box_->SetLayoutManager(std::make_unique<views::BoxLayout>(
          views::BoxLayout::Orientation::kVertical, gfx::Insets(), 6));
      action_box_->AddChildView(MakeLabel(u"Review proposed action"));
      action_review_ = action_box_->AddChildView(MakeTextArea());
      action_review_->SetReadOnly(true);
      action_review_->SetAccessibleName(u"Proposed action details");
      action_review_->SetPreferredSize(gfx::Size(280, 95));
      action_box_->AddChildView(MakeButton(base::BindRepeating(
          &NativeAgentPanel::ExecuteAction, base::Unretained(this)), u"Approve and perform once", true));
      action_box_->AddChildView(MakeButton(base::BindRepeating(
          &NativeAgentPanel::DeclineAction, base::Unretained(this)), u"Reject action"));
      action_box_->SetVisible(false);
    }
    link_ = root->AddChildView(MakeTextArea());
    link_->SetReadOnly(true);
    link_->SetAccessibleName(u"Proposed destination");
    link_->SetPreferredSize(gfx::Size(280, 52));
    links_combo_ = root->AddChildView(MakeCombo());
    links_combo_->SetTooltipTextAndAccessibleName(u"Proposed links");
    links_combo_->SetCallback(base::BindRepeating(
        &NativeAgentPanel::LinkSelectionChanged, base::Unretained(this)));
    open_link_ = root->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::OpenLink, base::Unretained(this)),
        u"Open reviewed link in new tab"));
    new_request_ = root->AddChildView(MakeButton(
        base::BindRepeating(&NativeAgentPanel::NewRequest, base::Unretained(this)),
        u"New request"));
    if (base::FeatureList::IsEnabled(kAgentActivity)) {
      root->AddChildView(MakeButton(base::BindRepeating(
          &NativeAgentPanel::ToggleActivity, base::Unretained(this)), u"Activity and permissions"));
      activity_box_ = root->AddChildView(std::make_unique<views::View>());
      activity_box_->SetLayoutManager(std::make_unique<views::BoxLayout>(
          views::BoxLayout::Orientation::kVertical, gfx::Insets(), 6));
      activity_text_ = activity_box_->AddChildView(MakeTextArea());
      activity_text_->SetReadOnly(true);
      activity_text_->SetAccessibleName(u"Agent activity and permissions");
      activity_text_->SetPreferredSize(gfx::Size(280, 140));
      activity_box_->AddChildView(MakeButton(base::BindRepeating(
          &NativeAgentPanel::RevokePermission, base::Unretained(this)), u"Revoke pending permission"));
      activity_box_->AddChildView(MakeButton(base::BindRepeating(
          &NativeAgentPanel::ClearActivity, base::Unretained(this)), u"Clear activity log"));
      activity_box_->SetVisible(false);
    }
    if (base::FeatureList::IsEnabled(kUsageDashboard)) {
      root->AddChildView(MakeButton(base::BindRepeating(
          &NativeAgentPanel::ToggleUsage, base::Unretained(this)), u"Usage dashboard"));
      usage_text_ = root->AddChildView(MakeTextArea());
      usage_text_->SetReadOnly(true);
      usage_text_->SetAccessibleName(u"Agent usage dashboard");
      usage_text_->SetPreferredSize(gfx::Size(280, 80));
      usage_text_->SetVisible(false);
    }
    review_->SetVisible(false);
    cancel_->SetVisible(false);
    result_->SetVisible(false);
    link_->SetVisible(false);
    links_combo_->SetVisible(false);
    open_link_->SetVisible(false);
    new_request_->SetVisible(false);
    ProviderChanged();
    Refresh();
  }

  ~NativeAgentPanel() override {
    weak_factory_.InvalidateWeakPtrs();
    mcp_timer_.Stop();
    pairing_.Stop();
    session_.Stop();
    ClearSources();
    for (auto& turn : history_) AgentCredentials::Clear(turn.content);
    history_.clear();
    AgentCredentials::Clear(pending_prompt_);
  }

  void Suspend() {
    ResetAction();
    const auto state = session_.GetStatus()->state;
    if (state == "preparing" || state == "review" || state == "running") {
      Cancel();
    }
    key_->SetText(u"");
    if (auth_login_pending_) {
      auth_.Cancel();
      auth_login_pending_ = false;
      signed_in_ = false;
      subscription_status_->SetText(u"Sign-in canceled.");
      subscription_button_->SetText(Provider() == "gemini-oauth" ? u"Sign in with Google" : u"Continue with ChatGPT");
    }
  }

  void SyncPins(const std::vector<content::WebContents*>& pinned) {
    Refresh();
    size_t first_idx = 0;
    size_t second_idx = 0;
    for (auto* contents : pinned) {
      if (!contents) continue;
      auto* frame = contents->GetPrimaryMainFrame();
      for (size_t i = 0; i < documents_.size(); ++i) {
        if (documents_[i].AsRenderFrameHostIfValid() == frame) {
          if (first_idx == 0) {
            first_idx = i + 1;
          } else if (second_idx == 0 && i + 1 != first_idx) {
            second_idx = i + 1;
          }
          break;
        }
      }
    }
    first_->SetSelectedIndex(first_idx);
    second_->SetSelectedIndex(second_idx);
    if (first_idx || second_idx) {
      status_->SetText(u"Spatial pins synced to Agent context.");
    }
  }

  void RefreshTabs() { Refresh(); }

 private:
  std::string Provider() const {
    switch (provider_->GetSelectedIndex().value_or(0)) {
      case 0: return "openai";
      case 1: return "gemini";
      case 2: return "anthropic";
      case 4: return "chatgpt-subscription";
      case 5: return "gemini-oauth";
      default: return "openai-compatible";
    }
  }

  std::string Endpoint() const {
    const auto provider = Provider();
    if (provider == "openai") return "https://api.openai.com/v1/chat/completions";
    if (provider == "chatgpt-subscription") return "https://api.openai.com/v1/responses";
    if (provider == "anthropic") return "https://api.anthropic.com/v1/messages";
    if (provider == "gemini" || provider == "gemini-oauth") {
      const auto model = Text(model_);
      return IsGeminiModel(model) ? std::string(kGeminiPrefix) + model +
                                     std::string(kGeminiSuffix) : "";
    }
    return Text(endpoint_);
  }

  std::string CredentialEndpoint() const {
    if (Provider() == "gemini") {
      return std::string(kGeminiCredentialOrigin);
    }
    return Endpoint();
  }

  void ProviderChanged() {
    const auto provider = Provider();
    const bool custom = provider == "openai-compatible";
    const bool chatgpt = provider == "chatgpt-subscription";
    const bool google = provider == "gemini-oauth";
    const bool subscription = chatgpt || google;
    auth_.Cancel();
    catalog_auth_.Cancel();
    models_.reset();
    model_slugs_.clear();
    account_ids_.clear();
    google_project_.clear();
    oauth_account_.clear();
    auth_notice_.clear();
    auth_login_pending_ = false;
    signed_in_ = false;
    model_->SetVisible(!chatgpt);
    chatgpt_model_->SetVisible(chatgpt);
    reload_models_->SetVisible(chatgpt);
    reload_models_->SetEnabled(false);
    chatgpt_model_->SetOwnedModel(Strings({u"Sign in to load models"}));
    chatgpt_model_->SetEnabled(false);
    endpoint_label_->SetVisible(custom);
    endpoint_->SetVisible(custom);
    local_preset_label_->SetVisible(custom);
    local_preset_->SetVisible(custom);
    key_label_->SetVisible(!subscription);
    key_->SetVisible(!subscription);
    saved_->SetVisible(!subscription);
    keys_->SetVisible(!subscription);
    subscription_->SetVisible(subscription);
    account_->SetVisible(false);
    google_config_->SetVisible(google);
    google_config_->SetText(u"");
    google_help_->SetVisible(google);
    manage_usage_->SetVisible(chatgpt);
    key_->SetText(u"");
    saved_->SetChecked(false);
    if (subscription) StartAuth(AgentOAuth::Operation::kStatus);
  }

  base::FilePath SubscriptionStateDir() const {
    auto* strip = window_ ? window_->GetTabStripModel() : nullptr;
    auto* contents = strip ? strip->GetActiveWebContents() : nullptr;
    if (!contents || contents->GetBrowserContext()->IsOffTheRecord()) return {};
    return contents->GetBrowserContext()->GetPath().Append(
        Provider() == "gemini-oauth" ? FILE_PATH_LITERAL("Darkwolf Gemini")
                                    : FILE_PATH_LITERAL("Darkwolf ChatGPT"));
  }

  void StartAuth(AgentOAuth::Operation operation, const std::string& account_id = {}) {
    const bool google = Provider() == "gemini-oauth";
    catalog_auth_.Cancel();
    models_.reset();
    model_slugs_.clear();
    chatgpt_model_->SetEnabled(false);
    auth_login_pending_ = operation == AgentOAuth::Operation::kLogin ||
                          operation == AgentOAuth::Operation::kAdd ||
                          operation == AgentOAuth::Operation::kSelect;
    subscription_button_->SetEnabled(auth_login_pending_);
    subscription_button_->SetText(auth_login_pending_ ? u"Cancel sign-in" :
        (google ? u"Sign in with Google" : u"Continue with ChatGPT"));
    subscription_status_->SetText(auth_login_pending_ ? u"Waiting for sign-in…" : u"Checking account…");
    account_->SetEnabled(false);
    auto callback = base::BindRepeating(&NativeAgentPanel::OnAuth,
                                        weak_factory_.GetWeakPtr(), operation);
    if (google) {
      const base::FilePath config(base::UTF16ToWide(google_config_->GetText()));
      auth_.StartGoogle(SubscriptionStateDir(), operation, std::move(callback), config);
    } else {
      auth_.Start(SubscriptionStateDir(), operation, std::move(callback), account_id);
    }
  }

  void ToggleSubscription() {
    if (auth_login_pending_) {
      auth_.Cancel();
      StartAuth(AgentOAuth::Operation::kStatus);
      return;
    }
    if (!signed_in_ && Provider() == "gemini-oauth" &&
        !base::FilePath(base::UTF16ToWide(google_config_->GetText())).IsAbsolute()) {
      subscription_status_->SetText(u"Enter the absolute path to your Google Desktop OAuth client JSON.");
      return;
    }
    StartAuth(signed_in_ ? AgentOAuth::Operation::kLogout : AgentOAuth::Operation::kLogin);
  }

  void AccountChanged() {
    const auto index = account_->GetSelectedIndex();
    if (!index || *index >= account_ids_.size()) return;
    if (account_ids_[*index].empty()) {
      StartAuth(AgentOAuth::Operation::kAdd);
    } else {
      StartAuth(AgentOAuth::Operation::kSelect, account_ids_[*index]);
    }
  }

  void UpdateAccounts(const base::DictValue& result) {
    const auto* accounts = result.FindList("accounts");
    const auto* active = result.FindString("active_id");
    if (!accounts) return;
    oauth_account_ = active && active->size() <= 200 ? *active : "";
    std::vector<std::u16string> labels;
    account_ids_.clear();
    size_t selected = 0;
    for (const auto& entry : *accounts) {
      const auto* account = entry.GetIfDict();
      const auto* id = account ? account->FindString("id") : nullptr;
      const auto* email = account ? account->FindString("email") : nullptr;
      if (!id || id->empty() || id->size() > 200) continue;
      if (active && *active == *id) selected = account_ids_.size();
      std::string label = email && !email->empty() ? *email : "ChatGPT account";
      label += " · " + id->substr(0, 12);
      if (!account->FindBool("signed_in").value_or(false)) label += " (signed out)";
      labels.push_back(base::UTF8ToUTF16(label));
      account_ids_.push_back(*id);
    }
    const bool has_accounts = !account_ids_.empty();
    labels.push_back(u"Add another ChatGPT account…");
    account_ids_.emplace_back();
    account_->SetOwnedModel(Strings(std::move(labels)));
    account_->SetSelectedIndex(selected);
    account_->SetVisible(has_accounts);
    account_->SetEnabled(true);
  }

  void OnAuth(AgentOAuth::Operation operation, base::DictValue result) {
    const bool google = Provider() == "gemini-oauth";
    if (!google && Provider() != "chatgpt-subscription") return;
    if (const auto* address = result.FindString("authorization_url")) {
      const GURL url(*address);
      const bool trusted = google ? (url.host() == "accounts.google.com" &&
                                      url.path() == "/o/oauth2/v2/auth")
                                  : (url.host() == "auth.openai.com" &&
                                      url.path() == "/api/accounts/authorize");
      if ((operation != AgentOAuth::Operation::kLogin && operation != AgentOAuth::Operation::kAdd &&
           operation != AgentOAuth::Operation::kSelect) ||
          !url.is_valid() || !url.SchemeIs("https") || !trusted ||
          url.has_username() || url.has_password() || url.has_port() ||
          url.has_ref()) {
        auth_.Cancel();
        auth_login_pending_ = false;
        subscription_status_->SetText(u"Unable to start sign-in.");
        subscription_button_->SetEnabled(true);
        subscription_button_->SetText(google ? u"Sign in with Google" : u"Continue with ChatGPT");
        return;
      }
      platform_util::OpenExternal(url);
      return;
    }
    auth_login_pending_ = false;
    const bool ok = result.FindBool("ok").value_or(false);
    const auto* state = result.FindString("state");
    signed_in_ = ok && state && *state == "signed_in";
    if (google) {
      const auto* project = result.FindString("project_id");
      const auto* session = result.FindString("session_id");
      google_project_ = project && IsGoogleProject(*project) ? *project : "";
      oauth_account_ = session && session->size() <= 200 ? *session : "";
      signed_in_ = signed_in_ && !google_project_.empty() && !oauth_account_.empty();
      google_config_->SetVisible(!signed_in_);
      if (signed_in_) google_config_->SetText(u"");
    } else {
      UpdateAccounts(result);
      if (operation == AgentOAuth::Operation::kStatus || operation == AgentOAuth::Operation::kSelect)
        signed_in_ = signed_in_ && !oauth_account_.empty();
    }
    subscription_button_->SetEnabled(true);
    subscription_button_->SetText(signed_in_ ? (google ? u"Sign out of Google" : u"Sign out of ChatGPT") :
        (google ? u"Sign in with Google" : u"Continue with ChatGPT"));
    account_->SetEnabled(true);
    if (!ok) {
      const auto* error = result.FindString("error");
      subscription_status_->SetText(error && error->size() <= 200
          ? base::UTF8ToUTF16(*error) : u"Account operation failed. Check sign-in setup and try again.");
    } else if (operation == AgentOAuth::Operation::kLogout &&
               !result.FindBool("revoked").value_or(false)) {
      subscription_status_->SetText(u"Signed out locally. Remote revocation could not be confirmed.");
    } else {
      subscription_status_->SetText(signed_in_ ?
          (google ? u"Google connected · Cloud project " + base::UTF8ToUTF16(google_project_)
                  : u"Using your ChatGPT plan.") :
          (google ? u"Enter the path to your Desktop OAuth client JSON to sign in."
                  : u"Sign in to use an eligible ChatGPT plan."));
    }
    if (operation == AgentOAuth::Operation::kStatus && !auth_notice_.empty()) {
      subscription_status_->SetText(auth_notice_);
      auth_notice_.clear();
    }
    if (!google && !ok && (operation == AgentOAuth::Operation::kLogin ||
                           operation == AgentOAuth::Operation::kAdd ||
                           operation == AgentOAuth::Operation::kSelect)) {
      auth_notice_ = subscription_status_->GetText();
      StartAuth(AgentOAuth::Operation::kStatus);
      return;
    }
    if (!google && operation == AgentOAuth::Operation::kLogout && ok &&
        !result.FindBool("revoked").value_or(false)) {
      auth_notice_ = subscription_status_->GetText();
    }
    if (!google && ok) {
      if (operation == AgentOAuth::Operation::kLogin || operation == AgentOAuth::Operation::kAdd ||
          operation == AgentOAuth::Operation::kSelect ||
          operation == AgentOAuth::Operation::kLogout) {
        StartAuth(AgentOAuth::Operation::kStatus);
      } else if (signed_in_) {
        LoadChatGptModels();
      }
    }
  }

  void LoadChatGptModels() {
    if (Provider() != "chatgpt-subscription" || !signed_in_) return;
    models_.reset();
    model_slugs_.clear();
    chatgpt_model_->SetEnabled(false);
    reload_models_->SetEnabled(false);
    chatgpt_model_->SetOwnedModel(Strings({u"Loading ChatGPT models…"}));
    catalog_auth_.Start(SubscriptionStateDir(), AgentOAuth::Operation::kToken,
        base::BindRepeating(&NativeAgentPanel::OnCatalogToken, weak_factory_.GetWeakPtr()));
  }

  void OnCatalogToken(base::DictValue result) {
    auto* token = result.FindString("access_token");
    const auto* account = result.FindString("active_id");
    auto* strip = window_ ? window_->GetTabStripModel() : nullptr;
    auto* contents = strip ? strip->GetActiveWebContents() : nullptr;
    if (Provider() != "chatgpt-subscription" || !signed_in_ || !token || !contents ||
        !account || *account != oauth_account_ ||
        !result.FindBool("ok").value_or(false) || contents->GetBrowserContext()->IsOffTheRecord()) {
      if (token) AgentCredentials::Clear(*token);
      chatgpt_model_->SetOwnedModel(Strings({u"Unable to load models"}));
      reload_models_->SetEnabled(signed_in_);
      return;
    }
    auto factory = contents->GetBrowserContext()->GetDefaultStoragePartition()
                       ->GetURLLoaderFactoryForBrowserProcess();
    models_ = std::make_unique<ChatGptModelsFetcher>(std::move(factory));
    std::string access_token;
    access_token.swap(*token);
    models_->Fetch(std::move(access_token), base::BindOnce(
        &NativeAgentPanel::OnModels, weak_factory_.GetWeakPtr()));
  }

  void OnModels(std::vector<ChatGptModel> models) {
    reload_models_->SetEnabled(signed_in_);
    std::vector<std::u16string> labels;
    model_slugs_.clear();
    for (auto& model : models) {
      model_slugs_.push_back(std::move(model.slug));
      labels.push_back(base::UTF8ToUTF16(model.display_name));
    }
    if (labels.empty()) {
      chatgpt_model_->SetOwnedModel(Strings({u"Unable to load models"}));
      subscription_status_->SetText(u"Could not load ChatGPT models. Try reloading.");
      return;
    }
    chatgpt_model_->SetOwnedModel(Strings(std::move(labels)));
    chatgpt_model_->SetSelectedIndex(0);
    chatgpt_model_->SetEnabled(true);
  }

  std::string SelectedModel() const {
    if (Provider() != "chatgpt-subscription") return Text(model_);
    const auto index = chatgpt_model_->GetSelectedIndex();
    return index && *index < model_slugs_.size() ? model_slugs_[*index] : "";
  }

  void LocalPresetChanged() {
    switch (local_preset_->GetSelectedIndex().value_or(0)) {
      case 1:
        endpoint_->SetText(u"http://127.0.0.1:11434/v1/chat/completions");
        if (Text(model_).empty()) model_->SetText(u"llama3.2");
        break;
      case 2:
        endpoint_->SetText(u"http://127.0.0.1:1234/v1/chat/completions");
        break;
      case 3:
        endpoint_->SetText(u"http://127.0.0.1:5272/v1/chat/completions");
        break;
      default:
        break;
    }
  }

  void Refresh() {
    documents_.clear();
    std::vector<std::u16string> names = {u"Select a tab"};
    if (window_ && window_->GetType() == BrowserWindowInterface::TYPE_NORMAL) {
      auto* strip = window_->GetTabStripModel();
      auto* active = strip ? strip->GetActiveWebContents() : nullptr;
      if (active && !active->GetBrowserContext()->IsOffTheRecord()) {
        for (int i = 0; i < strip->count(); ++i) {
          auto* contents = strip->GetWebContentsAt(i);
          auto* frame = contents->GetPrimaryMainFrame();
          if (contents->GetBrowserContext() != active->GetBrowserContext() ||
              contents->GetController().GetPendingEntry() || frame->IsErrorDocument() ||
              !frame->GetLastCommittedURL().SchemeIsHTTPOrHTTPS() ||
              frame->GetLastCommittedOrigin().opaque()) continue;
          documents_.push_back(frame->GetWeakDocumentPtr());
          names.push_back(contents->GetTitle() + u" — " +
              base::UTF8ToUTF16(frame->GetLastCommittedOrigin().Serialize()));
        }
      }
    }
    first_->SetOwnedModel(Strings(names));
    second_->SetOwnedModel(Strings(std::move(names)));
    first_->SetSelectedIndex(0);
    second_->SetSelectedIndex(0);
    status_->SetText(documents_.empty() ? u"No web pages available. You can still ask a question."
                                      : u"Choose pages to share, or ask without pages.");
  }

  void SaveKey() {
    auto key = base::UTF16ToUTF8(key_->GetText());
    if (key.empty()) {
      status_->SetText(u"Enter a key and the provider endpoint first.");
      return;
    }
    session_.SaveCredential(Provider(), CredentialEndpoint(), key,
        base::BindOnce(&NativeAgentPanel::KeyChanged, weak_factory_.GetWeakPtr(), true));
    AgentCredentials::Clear(key);
    key_->SetText(u"");
  }

  void DeleteKey() {
    session_.DeleteCredential(Provider(), CredentialEndpoint(),
        base::BindOnce(&NativeAgentPanel::KeyChanged, weak_factory_.GetWeakPtr(), false));
  }

  void KeyChanged(bool saved, bool ok) {
    status_->SetText(ok ? (saved ? u"Key saved for this provider." : u"Saved key removed.")
                        : u"Could not change the saved key. Check the endpoint and key.");
  }

  void ToggleMcpPairing() {
    if (mcp_paired_) {
      EndMcpPairing();
      return;
    }
    auto a = first_->GetSelectedIndex().value_or(0);
    auto b = second_->GetSelectedIndex().value_or(0);
    std::vector<content::WeakDocumentPtr> selected;
    if (a && a <= documents_.size()) selected.push_back(documents_[a - 1]);
    if (b && b <= documents_.size() && b != a) selected.push_back(documents_[b - 1]);
    std::string descriptor;
    if (!pairing_.Start(std::move(selected), descriptor)) {
      status_->SetText(u"Could not start MCP pairing. Ensure the window is active.");
      return;
    }
    mcp_paired_ = true;
    mcp_pair_btn_->SetText(u"End MCP pairing");
    mcp_descriptor_->SetText(base::UTF8ToUTF16(descriptor));
    mcp_descriptor_->SetVisible(true);
    status_->SetText(u"MCP paired (5 min). Copy descriptor to DARKWOLF_MCP_PAIRING.");
    mcp_timer_.Start(FROM_HERE, base::Milliseconds(400), this,
                     &NativeAgentPanel::PollMcp);
  }

  void EndMcpPairing() {
    mcp_timer_.Stop();
    pairing_.Stop();
    mcp_paired_ = false;
    mcp_proposal_id_.clear();
    mcp_proposal_prompt_.clear();
    mcp_proposal_urls_.clear();
    mcp_pair_btn_->SetText(u"Pair MCP (Antigravity)");
    mcp_descriptor_->SetText(u"");
    mcp_descriptor_->SetVisible(false);
    mcp_proposal_box_->SetVisible(false);
    status_->SetText(u"MCP pairing ended.");
  }

  void PollMcp() {
    if (!mcp_paired_) return;
    std::string id;
    std::string prompt;
    std::vector<GURL> urls;
    if (!pairing_.GetProposal(id, prompt, &urls)) {
      EndMcpPairing();
      return;
    }
    if (id.empty() || id == mcp_proposal_id_) return;
    mcp_proposal_id_ = std::move(id);
    mcp_proposal_prompt_ = std::move(prompt);
    mcp_proposal_urls_ = std::move(urls);
    std::string display = "Proposed task:\n" + mcp_proposal_prompt_;
    if (!mcp_proposal_urls_.empty()) {
      display += "\n\nProposed URLs (will open on Accept):";
      for (const auto& u : mcp_proposal_urls_) {
        display += "\n- " + u.spec();
      }
    }
    mcp_proposal_text_->SetText(base::UTF8ToUTF16(display));
    mcp_proposal_box_->SetVisible(true);
    status_->SetText(u"External MCP client proposed a task. Review locally.");
  }

  void AcceptMcpProposal() {
    if (mcp_proposal_id_.empty()) return;
    const auto id = std::exchange(mcp_proposal_id_, {});
    const auto prompt = std::exchange(mcp_proposal_prompt_, {});
    const auto urls = std::exchange(mcp_proposal_urls_, {});
    pairing_.Resolve(id, true);
    prompt_->SetText(base::UTF8ToUTF16(prompt));
    mcp_proposal_box_->SetVisible(false);
    if (!urls.empty() && window_ && window_->IsActive()) {
      auto* strip = window_->GetTabStripModel();
      auto* contents = strip ? strip->GetActiveWebContents() : nullptr;
      if (contents) {
        for (const auto& url : urls) {
          auto params = content::OpenURLParams::CreateBrowserInitiated(
              url, WindowOpenDisposition::kNewBackgroundTab, ui::PAGE_TRANSITION_LINK);
          contents->OpenURL(params, {});
        }
      }
    }
    status_->SetText(u"MCP proposal copied to draft. Prepare review to send.");
  }

  void DeclineMcpProposal() {
    if (mcp_proposal_id_.empty()) return;
    const auto id = std::exchange(mcp_proposal_id_, {});
    mcp_proposal_prompt_.clear();
    mcp_proposal_urls_.clear();
    pairing_.Resolve(id, false);
    mcp_proposal_box_->SetVisible(false);
    status_->SetText(u"MCP proposal declined.");
  }

  void Prepare() {
    if ((Provider() == "chatgpt-subscription" || Provider() == "gemini-oauth") && !signed_in_) {
      status_->SetText(u"Sign in before preparing a request.");
      return;
    }
    if (SelectedModel().empty()) {
      status_->SetText(u"Enter or select a provider model first.");
      return;
    }
    auto a = first_->GetSelectedIndex().value_or(0);
    auto b = second_->GetSelectedIndex().value_or(0);
    if ((a && a == b) || a > documents_.size() || b > documents_.size()) {
      status_->SetText(u"Select different pages or leave them unselected.");
      return;
    }
    std::vector<content::WeakDocumentPtr> selected;
    if (a) selected.push_back(documents_[a - 1]);
    if (b) selected.push_back(documents_[b - 1]);
    ResetAction();
    ClearSources();
    for (const auto& document : selected) {
      auto* frame = document.AsRenderFrameHostIfValid();
      auto* contents = frame ? content::WebContents::FromRenderFrameHost(frame) : nullptr;
      if (!frame || !contents) {
        status_->SetText(u"A selected page is no longer available. Refresh tabs.");
        return;
      }
      sources_.push_back({document, frame->GetLastCommittedURL(), contents->GetTitle(), {}, {}});
    }
    pending_actions_ = allow_actions_ && allow_actions_->GetChecked() &&
                       base::FeatureList::IsEnabled(kAgentActions) && !selected.empty();
    request_counted_ = false;
    request_provider_ = Provider();
    request_model_ = SelectedModel();
    LogEvent(u"Prepared request with " + base::NumberToString16(selected.size()) + u" selected pages.");
    auto key = base::UTF16ToUTF8(key_->GetText());
    auto prompt = base::UTF16ToUTF8(prompt_->GetText());
    std::vector<ConversationTurn> history;
    if (continue_->GetChecked()) {
      history = history_;
    }
    pending_prompt_ = prompt;
    config_->SetEnabled(false);
    config_->SetVisible(false);
    cancel_->SetVisible(true);
    result_->SetText(u"");
    result_->SetVisible(false);
    links_.clear();
    link_url_ = GURL();
    link_->SetVisible(false);
    links_combo_->SetVisible(false);
    open_link_->SetVisible(false);
    status_->SetText(u"Preparing the request for review…");
    session_.PrepareWithHistory(
        std::move(selected), Provider(), Endpoint(), SelectedModel(), key,
        saved_->GetChecked(), prompt, std::move(history), redact_pii_->GetChecked(), pending_actions_,
        oauth_account_, google_project_,
        base::BindOnce(&NativeAgentPanel::Prepared, weak_factory_.GetWeakPtr()));
    AgentCredentials::Clear(key);
    AgentCredentials::Clear(prompt);
    key_->SetText(u"");
  }

  void Prepared(bool ok, const std::string& id, const std::string& body,
                const std::string& error) {
    if (!ok) {
      Finish(error.empty() ? u"Unable to prepare the request." : base::UTF8ToUTF16(error));
      return;
    }
    const auto& pages = session_.GetReviewedPages();
    if (base::FeatureList::IsEnabled(kAgentCitations) && pages.size() == sources_.size()) {
      for (size_t i = 0; i < pages.size(); ++i) sources_[i].excerpt = pages[i];
    }
    review_id_ = id;
    destination_->SetText(u"Destination\n" + base::UTF8ToUTF16(Endpoint()) +
        (Provider() == "gemini-oauth" ? u"\nCloud project: " + base::UTF8ToUTF16(google_project_)
                                     : u""));
    outbound_->SetText(base::UTF8ToUTF16(body));
    review_->SetVisible(true);
    const size_t pii_count = AgentSession::CountPii(body);
    if (pii_count > 0) {
      status_->SetText(u"Warning: " + base::NumberToString16(pii_count) +
                       u" potential PII/secret item(s) detected in request. Review carefully.");
    } else if (redact_pii_->GetChecked()) {
      status_->SetText(u"Automatic redaction is enabled. It can miss sensitive data. Review the exact request.");
    } else {
      status_->SetText(u"Review the exact request below before sending.");
    }
  }

  void Approve() {
    if (review_id_.empty()) return;
    auto id = std::exchange(review_id_, {});
    review_->SetVisible(false);
    outbound_->SetText(u"");
    result_->SetText(u"");
    result_->SetVisible(true);
    status_->SetText(u"Streaming response…");
    session_.Approve(id, base::BindOnce(&NativeAgentPanel::Approved,
                                         weak_factory_.GetWeakPtr()));
  }

  void Approved(bool ok, const std::string& error) {
    if (!ok) {
      Finish(error.empty() ? u"The request was denied." : base::UTF8ToUTF16(error));
    }
  }

  struct Source {
    content::WeakDocumentPtr document;
    GURL url;
    std::u16string title;
    std::string excerpt;
    std::string quote;
  };

  struct ProposedAction {
    size_t source = 0;
    std::string operation;
    std::string target;
    std::string value;
    int node_id = 0;
    ax::mojom::Role node_role = ax::mojom::Role::kUnknown;
    std::string node_url;
  };

  bool SourceValid(size_t index) const {
    return window_ && index < sources_.size() &&
        AreWindowAgentDocumentsValid(*window_, nullptr, {sources_[index].document},
                                     {sources_[index].url});
  }

  void ClearSources() {
    for (auto& source : sources_) {
      AgentCredentials::Clear(source.excerpt);
      AgentCredentials::Clear(source.quote);
    }
    sources_.clear();
    if (source_preview_) source_preview_->SetText(u"");
  }

  void OfferSources(const std::string& output) {
    if (!source_box_ || !base::FeatureList::IsEnabled(kAgentCitations) || sources_.empty()) return;
    std::vector<std::u16string> labels;
    for (size_t i = 0; i < sources_.size(); ++i) {
      // A quote is usable for in-page navigation only if it occurs verbatim in
      // the reviewed, redacted source text. Unsupported citations stay visible
      // as page excerpts without claiming a verified passage.
      const std::string marker = "[" + std::to_string(i + 1) + "]";
      size_t pos = 0;
      while ((pos = output.find(marker, pos)) != std::string::npos) {
        pos += marker.size();
        size_t begin = output.find_first_not_of(" \t", pos);
        if (begin == std::string::npos || output[begin] != '"') continue;
        size_t end = output.find('"', begin + 1);
        if (end == std::string::npos || end - begin < 5 || end - begin > 201) continue;
        auto quote = output.substr(begin + 1, end - begin - 1);
        if (sources_[i].excerpt.find(quote) != std::string::npos) {
          sources_[i].quote = std::move(quote);
          break;
        }
      }
      labels.push_back(u"[" + base::NumberToString16(i + 1) + u"] " + sources_[i].title +
          u" — " + base::UTF8ToUTF16(url::Origin::Create(sources_[i].url).Serialize()));
    }
    source_combo_->SetOwnedModel(Strings(std::move(labels)));
    source_combo_->SetSelectedIndex(0);
    UpdateSourcePreview();
    source_box_->SetVisible(true);
  }

  void UpdateSourcePreview() {
    if (!source_preview_ || !source_combo_) return;
    size_t index = source_combo_->GetSelectedIndex().value_or(sources_.size());
    if (index >= sources_.size()) {
      source_preview_->SetText(u"");
      return;
    }
    const auto& source = sources_[index];
    if (!source.quote.empty()) {
      source_preview_->SetText(u"Matched quotation\n" + base::UTF8ToUTF16(source.quote));
    } else {
      source_preview_->SetText(u"Reviewed page excerpt (no matching quotation)\n" +
                               base::UTF8ToUTF16(source.excerpt.substr(0, 500)));
    }
  }

  void OpenSource() {
    size_t index = source_combo_->GetSelectedIndex().value_or(sources_.size());
    if (!SourceValid(index)) {
      status_->SetText(u"This source has closed or changed.");
      return;
    }
    auto* contents = content::WebContents::FromRenderFrameHost(
        sources_[index].document.AsRenderFrameHostIfValid());
    auto* strip = window_->GetTabStripModel();
    int tab = strip && contents ? strip->GetIndexOfWebContents(contents) : -1;
    if (tab >= 0) {
      strip->ActivateTabAt(tab);
      if (!sources_[index].quote.empty() && SourceValid(index)) {
        auto options = blink::mojom::FindOptions::New();
        contents->Find(base::UTF8ToUTF16(sources_[index].quote), std::move(options),
                       true, [](int) {});
      }
    }
  }

  void LogEvent(std::u16string event) {
    if (!base::FeatureList::IsEnabled(kAgentActivity)) return;
    if (activity_.size() == 100) activity_.erase(activity_.begin());
    activity_.push_back(std::move(event));
    UpdateActivity();
  }

  void UpdateActivity() {
    if (!activity_text_) return;
    std::u16string text = u"Permissions are limited to the selected documents for each request.\n";
    if (!sources_.empty()) {
      text += u"Last selected pages\n";
      for (const auto& source : sources_) {
        text += base::UTF8ToUTF16(url::Origin::Create(source.url).Serialize()) + u"\n";
      }
    }
    if (proposed_action_) text += u"One action is awaiting approval.\n";
    text += u"\nRecent activity\n";
    for (const auto& event : activity_) text += event + u"\n";
    activity_text_->SetText(text);
  }

  void ToggleActivity() {
    if (!activity_box_) return;
    UpdateActivity();
    activity_box_->SetVisible(!activity_box_->GetVisible());
  }

  void RevokePermission() {
    ResetAction();
    Cancel();
    LogEvent(u"Pending permission revoked.");
    status_->SetText(u"Pending request and action permissions revoked.");
  }

  void ClearActivity() {
    activity_.clear();
    UpdateActivity();
  }

  void RecordUsage() {
    if (!base::FeatureList::IsEnabled(kUsageDashboard) || !request_counted_) return;
    const AgentUsage usage = session_.GetUsage();
    auto& totals = usage_by_model_[{request_provider_, request_model_}];
    if (usage.input_tokens) {
      totals.input_tokens += *usage.input_tokens;
      ++totals.input_reports;
    }
    if (usage.output_tokens) {
      totals.output_tokens += *usage.output_tokens;
      ++totals.output_reports;
    }
    request_counted_ = false;
    UpdateUsage();
  }

  void UpdateUsage() {
    if (!usage_text_) return;
    std::u16string text = u"Usage this session\n";
    for (const auto& [key, totals] : usage_by_model_) {
      text += base::UTF8ToUTF16(key.first + " / " + key.second) + u"\n";
      text += u"Approved requests: " + base::NumberToString16(totals.requests) + u"\n";
      text += u"Reported input tokens: " + (totals.input_reports ? base::NumberToString16(totals.input_tokens) : u"Unavailable") + u"\n";
      text += u"Reported output tokens: " + (totals.output_reports ? base::NumberToString16(totals.output_tokens) : u"Unavailable") + u"\n\n";
    }
    text += u"Counts include only reported usage. Cost and quota are unavailable here. Check your provider for billing.";
    usage_text_->SetText(text);
  }

  void ToggleUsage() {
    if (!usage_text_) return;
    UpdateUsage();
    usage_text_->SetVisible(!usage_text_->GetVisible());
  }

  void OfferAction(const std::string& output) {
    if (!action_box_ || !base::FeatureList::IsEnabled(kAgentActions)) return;
    constexpr std::string_view start_tag = "<darkwolf_action>";
    constexpr std::string_view end_tag = "</darkwolf_action>";
    const size_t start = output.find(start_tag);
    if (start == std::string::npos || output.find(start_tag, start + start_tag.size()) != std::string::npos) return;
    const size_t end = output.find(end_tag, start + start_tag.size());
    if (end == std::string::npos || end - start > 4096 ||
        !base::TrimWhitespaceASCII(std::string_view(output).substr(end + end_tag.size()),
                                   base::TRIM_ALL).empty()) return;
    auto parsed = base::JSONReader::Read(std::string_view(output).substr(
        start + start_tag.size(), end - start - start_tag.size()), base::JSON_PARSE_RFC);
    if (!parsed || !parsed->is_dict()) return;
    const auto& dict = parsed->GetDict();
    auto page = dict.FindInt("page");
    const auto* operation = dict.FindString("operation");
    const auto* target = dict.FindString("target");
    const auto* value = dict.FindString("value");
    if (!page || *page < 1 || static_cast<size_t>(*page) > sources_.size() ||
        !operation || !target || target->empty() || target->size() > 2048 ||
        !IsReviewTextSafe(*target) || (value && !IsReviewTextSafe(*value)) ||
        (*operation != "click" && *operation != "type" && *operation != "navigate") ||
        (*operation == "type" && (!value || value->empty() || value->size() > 1000)) ||
        (*operation != "type" && value)) return;
    std::string reviewed_target = *target;
    if (*operation == "navigate") {
      const GURL destination(*target);
      if (!destination.is_valid() || !destination.SchemeIs("https") ||
          destination.has_username() || destination.has_password()) return;
      reviewed_target = destination.spec();
    }
    const size_t index = static_cast<size_t>(*page - 1);
    if (!SourceValid(index)) return;
    proposed_action_ = ProposedAction{index, *operation, std::move(reviewed_target),
                                      value ? *value : "", 0, ax::mojom::Role::kUnknown, {}};
    if (*operation == "navigate") {
      ShowActionReview();
      return;
    }
    auto* frame = sources_[index].document.AsRenderFrameHostIfValid();
    auto* contents = content::WebContents::FromRenderFrameHost(frame);
    action_mode_ = content::BrowserAccessibilityState::GetInstance()
        ->CreateScopedModeForWebContents(contents, ui::kAXModeComplete);
    action_attempts_ = 0;
    ResolveAction();
  }

  // Resolve against the live main-frame tree, whose IDs can be used for an
  // accessibility action. Snapshot IDs are remapped when trees are combined.
  ui::AXNode* FindActionNode(const ProposedAction& action) const {
    if (!SourceValid(action.source)) return nullptr;
    auto* frame = sources_[action.source].document.AsRenderFrameHostIfValid();
    auto* manager = ui::AXTreeManager::FromID(frame->GetAXTreeID());
    if (!manager || !manager->GetRoot()) return nullptr;
    std::vector<ui::AXNode*> stack = {manager->GetRoot()};
    ui::AXNode* match = nullptr;
    size_t visited = 0;
    while (!stack.empty() && visited++ < 10000) {
      auto* node = stack.back();
      stack.pop_back();
      const auto& data = node->data();
      if (data.IsInvisible()) continue;
      const bool role_matches = action.operation == "click"
          ? (data.role == ax::mojom::Role::kButton || data.role == ax::mojom::Role::kLink)
          : data.role == ax::mojom::Role::kTextField;
      if (role_matches && !data.IsInvisibleOrIgnored() && !data.IsPasswordField() &&
          data.GetRestriction() == ax::mojom::Restriction::kNone &&
          node->GetNameUTF8() == action.target) {
        if (match) return nullptr;
        match = node;
      }
      for (const auto& child : node->GetAllChildren()) stack.push_back(child.get());
    }
    return stack.empty() ? match : nullptr;
  }

  bool NodeMatchesAction(const ui::AXNode* node, const ProposedAction& action) const {
    return node && node->id() == action.node_id && node->data().role == action.node_role &&
           node->data().GetStringAttribute(ax::mojom::StringAttribute::kUrl) == action.node_url;
  }

  void ResolveAction() {
    if (!proposed_action_ || !SourceValid(proposed_action_->source)) {
      ResetAction();
      return;
    }
    if (auto* node = FindActionNode(*proposed_action_)) {
      proposed_action_->node_id = node->id();
      proposed_action_->node_role = node->data().role;
      proposed_action_->node_url = node->data().GetStringAttribute(ax::mojom::StringAttribute::kUrl);
      if (!proposed_action_->node_url.empty()) {
        const GURL url(proposed_action_->node_url);
        if (!url.is_valid() || !url.SchemeIsHTTPOrHTTPS() || url.has_username() || url.has_password()) {
          ResetAction();
          status_->SetText(u"This control has an unsupported destination. No action was performed.");
          return;
        }
      }
      ShowActionReview();
      return;
    }
    if (++action_attempts_ < 10) {
      action_timer_.Start(FROM_HERE, base::Milliseconds(200), this,
                          &NativeAgentPanel::ResolveAction);
      return;
    }
    ResetAction();
    status_->SetText(u"The proposed control could not be uniquely identified. No action was performed.");
  }

  void ShowActionReview() {
    if (!proposed_action_) return;
    const auto& action = *proposed_action_;
    std::string details = "Page: " + sources_[action.source].url.spec() + "\nOperation: " +
        action.operation + "\nTarget: " + action.target;
    if (action.operation == "type") details += "\nText: " + action.value;
    if (action.operation == "click" && !action.node_url.empty()) {
      details += "\nLink destination: " + GURL(action.node_url).spec();
    }
    if (action.operation == "click") {
      details += "\nWarning: clicking may submit a form, navigate, or change data on the site.";
    }
    details += "\nThis action will be performed once if approved.";
    action_review_->SetText(base::UTF8ToUTF16(details));
    action_box_->SetVisible(true);
    UpdateActivity();
    LogEvent(u"Action proposal awaiting review.");
  }

  void ExecuteAction() {
    if (!proposed_action_ || !pending_actions_ || !base::FeatureList::IsEnabled(kAgentActions)) return;
    const auto action = *proposed_action_;
    if (!SourceValid(action.source)) {
      ResetAction();
      status_->SetText(u"The source changed. Action canceled.");
      return;
    }
    auto* frame = sources_[action.source].document.AsRenderFrameHostIfValid();
    auto* contents = content::WebContents::FromRenderFrameHost(frame);
    auto* strip = window_->GetTabStripModel();
    const int tab = strip && contents ? strip->GetIndexOfWebContents(contents) : -1;
    if (tab < 0) {
      ResetAction();
      status_->SetText(u"The source closed. Action canceled.");
      return;
    }
    if (action.operation != "navigate") {
      auto* node = FindActionNode(action);
      if (!NodeMatchesAction(node, action)) {
        ResetAction();
        status_->SetText(u"The control changed. Action canceled.");
        return;
      }
    }
    strip->ActivateTabAt(tab);
    if (!SourceValid(action.source)) {
      ResetAction();
      status_->SetText(u"The source changed. Action canceled.");
      return;
    }
    if (action.operation == "navigate") {
      GURL destination(action.target);
      if (!destination.is_valid() || !destination.SchemeIs("https") ||
          destination.has_username() || destination.has_password()) {
        ResetAction();
        return;
      }
      content::NavigationController::LoadURLParams params(destination);
      params.transition_type = ui::PAGE_TRANSITION_TYPED;
      contents->GetController().LoadURLWithParams(params);
    } else {
      auto* node = FindActionNode(action);
      if (!NodeMatchesAction(node, action)) {
        ResetAction();
        status_->SetText(u"The control changed. Action canceled.");
        return;
      }
      ui::AXActionData data;
      data.target_tree_id = frame->GetAXTreeID();
      data.target_node_id = node->id();
      data.action = action.operation == "click" ? ax::mojom::Action::kDoDefault
                                                : ax::mojom::Action::kSetValue;
      if (action.operation == "type") data.value = action.value;
      frame->AccessibilityPerformAction(data);
    }
    proposed_action_.reset();
    action_box_->SetVisible(false);
    action_review_->SetText(u"");
    pending_actions_ = false;
    // Keep accessibility enabled long enough for the renderer to receive the action.
    action_release_timer_.Start(FROM_HERE, base::Seconds(2), this,
                                &NativeAgentPanel::ResetAction);
    LogEvent(u"Approved and dispatched one action.");
    status_->SetText(u"Approved action sent to the selected tab.");
  }

  void ResetAction() {
    action_timer_.Stop();
    action_release_timer_.Stop();
    proposed_action_.reset();
    action_mode_.reset();
    pending_actions_ = false;
    if (action_box_) action_box_->SetVisible(false);
    if (action_review_) action_review_->SetText(u"");
    UpdateActivity();
  }

  void DeclineAction() {
    ResetAction();
    LogEvent(u"Action proposal rejected.");
    status_->SetText(u"Action rejected.");
  }

  void OnSessionStatus(const mojom::AgentStatus& status) {
    if (status.state == "running") {
      if (!request_counted_) {
        request_counted_ = true;
        if (base::FeatureList::IsEnabled(kUsageDashboard)) {
          ++usage_by_model_[{request_provider_, request_model_}].requests;
        }
        LogEvent(u"Approved provider request.");
      }
      result_->SetVisible(true);
      result_->SetText(base::UTF8ToUTF16(status.output));
      return;
    }
    if (status.state == "completed") {
      RecordUsage();
      LogEvent(u"Provider response completed.");
      if (history_.size() >= 12) {
        history_.erase(history_.begin(), history_.begin() + 2);
      }
      history_.push_back(ConversationTurn{"user", std::move(pending_prompt_)});
      history_.push_back(ConversationTurn{"assistant", status.output});
      continue_->SetEnabled(true);
      continue_->SetChecked(true);
      result_->SetText(base::UTF8ToUTF16(status.output));
      result_->SetVisible(true);
      OfferLinks(status.output);
      OfferSources(status.output);
      Finish(u"Request completed.", false);
      if (pending_actions_) OfferAction(status.output);
      new_request_->SetVisible(true);
    } else if (status.state == "failed" || status.state == "stale") {
      RecordUsage();
      LogEvent(u"Request stopped.");
      Finish(status.error.empty() ? u"The request stopped." : base::UTF8ToUTF16(status.error));
    }
  }

  // Extract all valid HTTP/HTTPS URLs from the provider output so the user can
  // review and deliberately open any of them. The model cannot navigate directly.
  void OfferLinks(const std::string& output) {
    links_.clear();
    std::vector<std::u16string> labels;
    size_t pos = 0;
    while (pos < output.size() && links_.size() < 12) {
      size_t start = output.find("https://", pos);
      const size_t http = output.find("http://", pos);
      if (http != std::string::npos && (start == std::string::npos || http < start)) {
        start = http;
      }
      if (start == std::string::npos) break;
      size_t end = output.find_first_of(" \t\r\n<>\"'`)]}", start);
      if (end == std::string::npos) end = output.size();
      pos = end;
      while (end > start && (output[end - 1] == '.' || output[end - 1] == ',' ||
                             output[end - 1] == ';')) {
        --end;
      }
      if (end - start > 2048) continue;
      GURL candidate(output.substr(start, end - start));
      if (!candidate.is_valid() || !candidate.SchemeIsHTTPOrHTTPS() ||
          candidate.has_username() || candidate.has_password()) {
        continue;
      }
      if (std::find(links_.begin(), links_.end(), candidate) == links_.end()) {
        links_.push_back(candidate);
        labels.push_back(base::UTF8ToUTF16(candidate.spec()));
      }
    }
    if (links_.empty()) return;
    link_url_ = links_.front();
    link_->SetText(u"Proposed destination\n" + labels.front());
    link_->SetVisible(true);
    links_combo_->SetOwnedModel(Strings(std::move(labels)));
    links_combo_->SetSelectedIndex(0);
    links_combo_->SetVisible(links_.size() > 1);
    open_link_->SetVisible(true);
  }

  void LinkSelectionChanged() {
    const auto idx = links_combo_->GetSelectedIndex().value_or(0);
    if (idx < links_.size()) {
      link_url_ = links_[idx];
      link_->SetText(u"Proposed destination\n" + base::UTF8ToUTF16(link_url_.spec()));
    }
  }

  void OpenLink() {
    if (!window_ || !window_->IsActive() || !link_url_.is_valid() ||
        !link_url_.SchemeIsHTTPOrHTTPS() || link_url_.has_username() ||
        link_url_.has_password()) return;
    auto* strip = window_->GetTabStripModel();
    auto* contents = strip ? strip->GetActiveWebContents() : nullptr;
    if (!contents) return;
    auto params = content::OpenURLParams::CreateBrowserInitiated(
        link_url_, WindowOpenDisposition::kNewForegroundTab, ui::PAGE_TRANSITION_LINK);
    contents->OpenURL(params, {});
  }

  void NewRequest() {
    ResetAction();
    ClearSources();
    if (source_box_) source_box_->SetVisible(false);
    config_->SetVisible(true);
    prompt_->SetText(u"");
    result_->SetText(u"");
    result_->SetVisible(false);
    link_->SetText(u"");
    link_->SetVisible(false);
    links_combo_->SetVisible(false);
    open_link_->SetVisible(false);
    new_request_->SetVisible(false);
    links_.clear();
    link_url_ = GURL();
    status_->SetText(u"Enter a task or ask a follow-up question.");
  }

  void Finish(std::u16string message, bool show_config = true) {
    review_id_.clear();
    AgentCredentials::Clear(pending_prompt_);
    outbound_->SetText(u"");
    review_->SetVisible(false);
    cancel_->SetVisible(false);
    config_->SetEnabled(true);
    config_->SetVisible(show_config);
    status_->SetText(message);
  }

  void Cancel() {
    RecordUsage();
    ResetAction();
    ClearSources();
    if (source_box_) source_box_->SetVisible(false);
    LogEvent(u"Request canceled.");
    weak_factory_.InvalidateWeakPtrs();
    session_.SetStatusCallback(base::BindRepeating(
        &NativeAgentPanel::OnSessionStatus, weak_factory_.GetWeakPtr()));
    session_.Stop();
    Finish(u"Request canceled.");
  }

  base::WeakPtr<BrowserWindowInterface> window_;
  AgentSession session_;
  AgentPairing pairing_;
  AgentOAuth auth_;
  AgentOAuth catalog_auth_;
  std::unique_ptr<ChatGptModelsFetcher> models_;
  std::vector<content::WeakDocumentPtr> documents_;
  raw_ptr<views::View> config_ = nullptr;
  raw_ptr<views::View> review_ = nullptr;
  raw_ptr<views::Combobox> provider_ = nullptr;
  raw_ptr<views::Combobox> local_preset_ = nullptr;
  raw_ptr<views::Label> local_preset_label_ = nullptr;
  raw_ptr<views::Combobox> first_ = nullptr;
  raw_ptr<views::Combobox> second_ = nullptr;
  raw_ptr<views::Textfield> model_ = nullptr;
  raw_ptr<views::Combobox> chatgpt_model_ = nullptr;
  raw_ptr<views::MdTextButton> reload_models_ = nullptr;
  raw_ptr<views::Combobox> account_ = nullptr;
  raw_ptr<views::Textfield> google_config_ = nullptr;
  raw_ptr<views::Label> google_help_ = nullptr;
  raw_ptr<views::MdTextButton> manage_usage_ = nullptr;
  raw_ptr<views::Textfield> endpoint_ = nullptr;
  raw_ptr<views::Textfield> key_ = nullptr;
  raw_ptr<views::Label> key_label_ = nullptr;
  raw_ptr<views::View> keys_ = nullptr;
  raw_ptr<views::View> subscription_ = nullptr;
  raw_ptr<views::Label> subscription_status_ = nullptr;
  raw_ptr<views::MdTextButton> subscription_button_ = nullptr;
  raw_ptr<views::Checkbox> saved_ = nullptr;
  raw_ptr<views::Checkbox> continue_ = nullptr;
  raw_ptr<views::Checkbox> redact_pii_ = nullptr;
  raw_ptr<views::Checkbox> allow_actions_ = nullptr;
  raw_ptr<views::Label> endpoint_label_ = nullptr;
  raw_ptr<views::Textarea> prompt_ = nullptr;
  raw_ptr<views::MdTextButton> mcp_pair_btn_ = nullptr;
  raw_ptr<views::Textarea> mcp_descriptor_ = nullptr;
  raw_ptr<views::View> mcp_proposal_box_ = nullptr;
  raw_ptr<views::Textarea> mcp_proposal_text_ = nullptr;
  raw_ptr<views::Textarea> outbound_ = nullptr;
  raw_ptr<views::Textarea> result_ = nullptr;
  raw_ptr<views::Label> status_ = nullptr;
  raw_ptr<views::Textarea> destination_ = nullptr;
  raw_ptr<views::Textarea> link_ = nullptr;
  raw_ptr<views::Combobox> links_combo_ = nullptr;
  raw_ptr<views::MdTextButton> open_link_ = nullptr;
  raw_ptr<views::MdTextButton> new_request_ = nullptr;
  raw_ptr<views::MdTextButton> cancel_ = nullptr;
  raw_ptr<views::View> source_box_ = nullptr;
  raw_ptr<views::Combobox> source_combo_ = nullptr;
  raw_ptr<views::Textarea> source_preview_ = nullptr;
  raw_ptr<views::View> action_box_ = nullptr;
  raw_ptr<views::Textarea> action_review_ = nullptr;
  raw_ptr<views::View> activity_box_ = nullptr;
  raw_ptr<views::Textarea> activity_text_ = nullptr;
  raw_ptr<views::Textarea> usage_text_ = nullptr;
  std::vector<Source> sources_;
  std::optional<ProposedAction> proposed_action_;
  std::unique_ptr<content::ScopedAccessibilityMode> action_mode_;
  base::OneShotTimer action_timer_;
  base::OneShotTimer action_release_timer_;
  int action_attempts_ = 0;
  bool pending_actions_ = false;
  bool request_counted_ = false;
  struct UsageTotals {
    int64_t requests = 0;
    int64_t input_tokens = 0;
    int64_t output_tokens = 0;
    int64_t input_reports = 0;
    int64_t output_reports = 0;
  };
  std::map<std::pair<std::string, std::string>, UsageTotals> usage_by_model_;
  std::string request_provider_;
  std::string request_model_;
  std::vector<std::u16string> activity_;
  std::string review_id_;
  std::vector<ConversationTurn> history_;
  std::string pending_prompt_;
  std::vector<GURL> links_;
  GURL link_url_;
  bool mcp_paired_ = false;
  bool auth_login_pending_ = false;
  bool signed_in_ = false;
  std::string google_project_;
  std::string oauth_account_;
  std::u16string auth_notice_;
  std::vector<std::string> account_ids_;
  std::vector<std::string> model_slugs_;
  std::string mcp_proposal_id_;
  std::string mcp_proposal_prompt_;
  std::vector<GURL> mcp_proposal_urls_;
  base::RepeatingTimer mcp_timer_;
  base::WeakPtrFactory<NativeAgentPanel> weak_factory_{this};
};

}  // namespace

std::unique_ptr<views::View> CreateNativeAgentPanel(BrowserWindowInterface* window) {
  CHECK(window);
  return std::make_unique<NativeAgentPanel>(*window);
}

void SuspendNativeAgentPanel(views::View* panel) {
  if (panel) {
    static_cast<NativeAgentPanel*>(panel)->Suspend();
  }
}

void SyncNativeAgentPanelPins(views::View* panel,
                              const std::vector<content::WebContents*>& pinned) {
  if (panel) {
    static_cast<NativeAgentPanel*>(panel)->SyncPins(pinned);
  }
}

void RefreshNativeAgentPanelTabs(views::View* panel) {
  if (panel) {
    static_cast<NativeAgentPanel*>(panel)->RefreshTabs();
  }
}

}  // namespace darkwolf
