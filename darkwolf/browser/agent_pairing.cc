#include "darkwolf/browser/agent_pairing.h"

#include <algorithm>
#include <optional>
#include <utility>

#include "base/functional/bind.h"
#include "base/json/json_reader.h"
#include "base/memory/raw_ref.h"
#include "base/memory/weak_ptr.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_ui.h"
#include "darkwolf/browser/agent_session.h"
#include "darkwolf/mcp-bridge/src/bridge.rs.h"

namespace darkwolf {
namespace {

bool ValidProposalId(const std::string& id) {
  return id.size() == 32 && std::ranges::all_of(id, [](char c) {
           return (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f');
         });
}

}  // namespace

class AgentPairing::Impl {
 public:
  explicit Impl(content::WebUI& web_ui) : web_ui_(web_ui) {}
  ~Impl() { Stop(); }

  bool Start(std::vector<content::WeakDocumentPtr> documents,
             std::string& descriptor) {
    Stop();
    descriptor.clear();
    if (!AreAgentDocumentsValid(*web_ui_, documents, {})) return false;
    documents_ = std::move(documents);
    for (const auto& document : documents_) {
      urls_.push_back(document.AsRenderFrameHostIfValid()->GetLastCommittedURL());
    }
    pipe_.emplace(mcp::start_pipe());
    descriptor = std::string((**pipe_).descriptor());
    if (descriptor.empty() || descriptor.size() > 1024) {
      descriptor.clear();
      Stop();
      return false;
    }
    deadline_ = base::TimeTicks::Now() + base::Minutes(5);
    timer_.Start(FROM_HERE, base::Milliseconds(250),
                 base::BindRepeating(&Impl::Check, weak_factory_.GetWeakPtr()));
    return true;
  }

  bool GetProposal(std::string& id, std::string& prompt) {
    id.clear();
    prompt.clear();
    Check();
    if (!pipe_) return false;
    id = pending_id_;
    prompt = pending_prompt_;
    return true;
  }

  bool Resolve(const std::string& id, bool accepted) {
    Check();
    if (!pipe_ || pending_id_.empty() || id != pending_id_) return false;
    // Resolving the local prompt does not authorize a provider request.
    // The user must still prepare and approve the exact outbound body.
    (void)accepted;
    pending_id_.clear();
    pending_prompt_.clear();
    proposal_deadline_ = {};
    return true;
  }

  void Stop() {
    weak_factory_.InvalidateWeakPtrs();
    timer_.Stop();
    if (pipe_) {
      (**pipe_).stop();
      pipe_.reset();
    }
    documents_.clear();
    urls_.clear();
    pending_id_.clear();
    pending_prompt_.clear();
    deadline_ = {};
    proposal_deadline_ = {};
  }

 private:
  void Check() {
    if (!pipe_) return;
    if (base::TimeTicks::Now() >= deadline_ ||
        !AreAgentDocumentsValid(*web_ui_, documents_, urls_, false)) {
      Stop();
      return;
    }
    if (!pending_id_.empty() && base::TimeTicks::Now() >= proposal_deadline_) {
      pending_id_.clear();
      pending_prompt_.clear();
      proposal_deadline_ = {};
    }
    // Poll on the browser thread even when another desktop app has focus.
    // Renderer timers may be throttled while the workspace is minimized.
    auto incoming = std::string((**pipe_).try_receive());
    if (incoming.empty() || incoming.size() > 8192) return;
    auto value = base::JSONReader::Read(incoming, base::JSON_PARSE_RFC);
    const auto* incoming_id = value && value->is_dict()
        ? value->GetDict().FindString("id") : nullptr;
    const auto* incoming_prompt = value && value->is_dict()
        ? value->GetDict().FindString("prompt") : nullptr;
    if (!incoming_id || !ValidProposalId(*incoming_id)) return;
    if (!pending_id_.empty() || !incoming_prompt || incoming_prompt->empty() ||
        incoming_prompt->size() > 4000) {
      (**pipe_).respond(*incoming_id, false);
      return;
    }
    if ((**pipe_).respond(*incoming_id, true)) {
      // Acknowledge only that the proposal is queued for local review.
      // No page data or provider output is returned to the helper.
      pending_id_ = *incoming_id;
      pending_prompt_ = *incoming_prompt;
      proposal_deadline_ = base::TimeTicks::Now() + base::Seconds(120);
    }
  }

  const raw_ref<content::WebUI> web_ui_;
  std::optional<rust::Box<mcp::PipeBridge>> pipe_;
  std::vector<content::WeakDocumentPtr> documents_;
  std::vector<GURL> urls_;
  std::string pending_id_, pending_prompt_;
  base::TimeTicks deadline_, proposal_deadline_;
  base::RepeatingTimer timer_;
  base::WeakPtrFactory<Impl> weak_factory_{this};
};

AgentPairing::AgentPairing(content::WebUI& web_ui)
    : impl_(std::make_unique<Impl>(web_ui)) {}
AgentPairing::~AgentPairing() = default;
bool AgentPairing::Start(std::vector<content::WeakDocumentPtr> documents,
                         std::string& descriptor) {
  return impl_->Start(std::move(documents), descriptor);
}
bool AgentPairing::GetProposal(std::string& id, std::string& prompt) {
  return impl_->GetProposal(id, prompt);
}
bool AgentPairing::Resolve(const std::string& id, bool accepted) {
  return impl_->Resolve(id, accepted);
}
void AgentPairing::Stop() { impl_->Stop(); }

}  // namespace darkwolf
