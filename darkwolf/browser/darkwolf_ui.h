#ifndef DARKWOLF_BROWSER_DARKWOLF_UI_H_
#define DARKWOLF_BROWSER_DARKWOLF_UI_H_

#include <memory>

#include "content/public/browser/webui_config.h"
#include "darkwolf/browser/overview.mojom-forward.h"
#include "mojo/public/cpp/bindings/pending_receiver.h"
#include "ui/webui/mojo_web_ui_controller.h"

namespace content {
class WebUI;
}

namespace darkwolf {

class DarkwolfUI : public ui::MojoWebUIController {
 public:
  explicit DarkwolfUI(content::WebUI* web_ui);
  ~DarkwolfUI() override;
  void BindInterface(mojo::PendingReceiver<mojom::TabOverview> receiver);

 private:
  class OverviewHandler;
  std::unique_ptr<OverviewHandler> handler_;
  WEB_UI_CONTROLLER_TYPE_DECL();
};

class DarkwolfUIConfig : public content::DefaultWebUIConfig<DarkwolfUI> {
 public:
  DarkwolfUIConfig();
  bool IsWebUIEnabled(content::BrowserContext* browser_context) override;
};

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_DARKWOLF_UI_H_
