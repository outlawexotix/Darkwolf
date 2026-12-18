#ifndef DARKWOLF_BROWSER_NATIVE_AGENT_PANEL_H_
#define DARKWOLF_BROWSER_NATIVE_AGENT_PANEL_H_

#include <memory>
#include <vector>

class BrowserWindowInterface;

namespace content {
class WebContents;
}

namespace views {
class View;
}

namespace darkwolf {

// Creates browser-owned controls. The containing window must outlive the view.
std::unique_ptr<views::View> CreateNativeAgentPanel(BrowserWindowInterface* window);
void SuspendNativeAgentPanel(views::View* panel);
void SyncNativeAgentPanelPins(views::View* panel,
                              const std::vector<content::WebContents*>& pinned);
void RefreshNativeAgentPanelTabs(views::View* panel);

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_NATIVE_AGENT_PANEL_H_
