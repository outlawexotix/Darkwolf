#ifndef DARKWOLF_BROWSER_AGENT_OAUTH_H_
#define DARKWOLF_BROWSER_AGENT_OAUTH_H_

#include <string>

#include "base/files/file_path.h"
#include "base/functional/callback.h"
#include "base/process/process.h"
#include "base/values.h"
#include "base/memory/weak_ptr.h"

namespace darkwolf {

// Runs the bundled OAuth helper with a private pipe. No credentials are passed
// in command lines or written to browser logs. Each instance owns one operation.
class AgentOAuth {
 public:
  enum class Operation { kLogin, kAdd, kSelect, kStatus, kLogout, kToken };
  using Callback = base::RepeatingCallback<void(base::DictValue)>;

  AgentOAuth();
  ~AgentOAuth();
  void Start(const base::FilePath& state_dir, Operation operation, Callback callback,
             const std::string& account_id = {});
  void StartGoogle(const base::FilePath& state_dir, Operation operation,
                   Callback callback, const base::FilePath& client_config = {});
  void Cancel();

 private:
  void StartHelper(const base::FilePath& state_dir, Operation operation,
                   Callback callback, const std::string& account_id,
                   bool google, const base::FilePath& client_config);
  void OnMessage(base::DictValue message);
  base::Process process_;
  Callback callback_;
  base::WeakPtrFactory<AgentOAuth> weak_factory_{this};
};

}  // namespace darkwolf
#endif  // DARKWOLF_BROWSER_AGENT_OAUTH_H_
