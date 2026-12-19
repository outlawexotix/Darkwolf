#ifndef DARKWOLF_BROWSER_AGENT_ENDPOINTS_H_
#define DARKWOLF_BROWSER_AGENT_ENDPOINTS_H_

#include <algorithm>
#include <string>
#include <string_view>

namespace darkwolf {

inline constexpr std::string_view kGeminiPrefix =
    "https://generativelanguage.googleapis.com/v1beta/models/";
inline constexpr std::string_view kGeminiSuffix = ":streamGenerateContent?alt=sse";
inline constexpr std::string_view kGeminiCredentialOrigin =
    "https://generativelanguage.googleapis.com";

inline bool IsGeminiModel(std::string_view model) {
  auto alphanumeric = [](unsigned char c) {
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
           (c >= '0' && c <= '9');
  };
  return !model.empty() && model.size() <= 200 && alphanumeric(model.front()) &&
         std::ranges::all_of(model, [&](unsigned char c) {
           return alphanumeric(c) || c == '.' || c == '_' || c == '-';
         });
}

inline bool IsGeminiEndpoint(std::string_view endpoint) {
  if (!endpoint.starts_with(kGeminiPrefix) || !endpoint.ends_with(kGeminiSuffix) ||
      endpoint.size() <= kGeminiPrefix.size() + kGeminiSuffix.size()) {
    return false;
  }
  return IsGeminiModel(endpoint.substr(kGeminiPrefix.size(),
      endpoint.size() - kGeminiPrefix.size() - kGeminiSuffix.size()));
}

inline bool IsGeminiEndpointForModel(std::string_view endpoint, std::string_view model) {
  return IsGeminiModel(model) && endpoint == std::string(kGeminiPrefix) +
      std::string(model) + std::string(kGeminiSuffix);
}

// Google Cloud project IDs are used in the quota-project request header.
inline bool IsGoogleProject(std::string_view project) {
  auto lower = [](char c) { return c >= 'a' && c <= 'z'; };
  auto digit = [](char c) { return c >= '0' && c <= '9'; };
  return project.size() >= 6 && project.size() <= 30 && lower(project.front()) &&
      (lower(project.back()) || digit(project.back())) &&
      std::ranges::all_of(project, [&](char c) { return lower(c) || digit(c) || c == '-'; });
}

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_AGENT_ENDPOINTS_H_
