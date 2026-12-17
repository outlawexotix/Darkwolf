#ifndef DARKWOLF_BROWSER_AGENT_CREDENTIALS_H_
#define DARKWOLF_BROWSER_AGENT_CREDENTIALS_H_

#include <string>
#include <string_view>

namespace darkwolf {

// Windows user + machine scoped. Only invoke on explicit user opt-in from a
// blocking-capable sequence. Never return saved keys to a renderer.
class AgentCredentials final {
 public:
  AgentCredentials() = delete;

  // Clears key on failure. Keep the output separate from the inputs.
  [[nodiscard]] static bool Read(std::string_view provider,
                                 std::string_view endpoint,
                                 std::string& key);
  // The caller owns key and must clear it when finished.
  [[nodiscard]] static bool Save(std::string_view provider,
                                 std::string_view endpoint,
                                 std::string_view key);
  // A missing credential is already deleted.
  [[nodiscard]] static bool Delete(std::string_view provider,
                                   std::string_view endpoint);
  static void Clear(std::string& key);
};

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_AGENT_CREDENTIALS_H_
