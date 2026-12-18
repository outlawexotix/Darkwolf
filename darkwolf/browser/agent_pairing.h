#ifndef DARKWOLF_BROWSER_AGENT_PAIRING_H_
#define DARKWOLF_BROWSER_AGENT_PAIRING_H_

#include <memory>
#include <string>
#include <vector>

#include "content/public/browser/weak_document_ptr.h"
#include "url/gurl.h"

namespace content {
class WebUI;
}

class BrowserWindowInterface;

namespace darkwolf {

// An explicitly paired, short-lived local proposal channel. It cannot read
// pages or dispatch a provider request. Both remain subject to AgentSession.
class AgentPairing {
 public:
  explicit AgentPairing(content::WebUI& web_ui);
  explicit AgentPairing(BrowserWindowInterface& window);
  ~AgentPairing();

  bool Start(std::vector<content::WeakDocumentPtr> documents,
             std::string& descriptor);
  bool GetProposal(std::string& id, std::string& prompt,
                   std::vector<GURL>* urls = nullptr);
  bool Resolve(const std::string& id, bool accepted);
  void Stop();

 private:
  class Impl;
  std::unique_ptr<Impl> impl_;
};

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_AGENT_PAIRING_H_
