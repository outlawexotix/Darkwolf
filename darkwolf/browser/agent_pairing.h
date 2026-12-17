#ifndef DARKWOLF_BROWSER_AGENT_PAIRING_H_
#define DARKWOLF_BROWSER_AGENT_PAIRING_H_

#include <memory>
#include <string>
#include <vector>

#include "content/public/browser/weak_document_ptr.h"

namespace content {
class WebUI;
}

namespace darkwolf {

// An explicitly paired, short-lived local proposal channel. It cannot read
// pages or dispatch a provider request. Both remain subject to AgentSession.
class AgentPairing {
 public:
  explicit AgentPairing(content::WebUI& web_ui);
  ~AgentPairing();

  bool Start(std::vector<content::WeakDocumentPtr> documents,
             std::string& descriptor);
  bool GetProposal(std::string& id, std::string& prompt);
  bool Resolve(const std::string& id, bool accepted);
  void Stop();

 private:
  class Impl;
  std::unique_ptr<Impl> impl_;
};

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_AGENT_PAIRING_H_
