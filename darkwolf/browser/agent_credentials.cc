#include "darkwolf/browser/agent_credentials.h"

#include <windows.h>
#include <bcrypt.h>
#include <wincred.h>

#include <algorithm>
#include <array>
#include <cstdint>

#include "base/strings/string_number_conversions.h"
#include "base/strings/utf_string_conversions.h"
#include "darkwolf/browser/agent_endpoints.h"
#include "url/gurl.h"

namespace darkwolf {
namespace {

bool ValidScope(std::string_view provider, std::string_view endpoint) {
  if (endpoint.empty() || endpoint.size() > 2048) {
    return false;
  }
  if (provider == "gemini") {
    return endpoint == kGeminiCredentialOrigin || IsGeminiEndpoint(endpoint);
  }
  const GURL url(endpoint);
  if (!url.is_valid() || url.spec() != endpoint || url.has_username() ||
      url.has_password() || url.has_query() || url.has_ref()) {
    return false;
  }
  if (provider == "openai") {
    return endpoint == "https://api.openai.com/v1/chat/completions";
  }
  if (provider == "anthropic") {
    return endpoint == "https://api.anthropic.com/v1/messages";
  }
  return provider == "openai-compatible" &&
         (url.SchemeIs("https") ||
          (url.SchemeIs("http") &&
           (url.host() == "127.0.0.1" || url.host() == "[::1]")));
}

bool ValidKey(std::string_view key) {
  return !key.empty() && key.size() <= CRED_MAX_CREDENTIAL_BLOB_SIZE &&
         std::ranges::all_of(key, [](unsigned char c) {
           return c >= 33 && c <= 126;
         });
}

// Hash the entire canonical endpoint, including port and path. Gemini keys
// are scoped to the Gemini API origin so switching models reuses the same key.
// Neither credential metadata nor the target name contains the endpoint or key.
std::wstring Target(std::string_view provider, std::string_view endpoint) {
  if (!ValidScope(provider, endpoint)) {
    return {};
  }
  const std::string_view canonical =
      provider == "gemini" ? kGeminiCredentialOrigin : endpoint;
  std::string scope(provider);
  scope.push_back('\0');
  scope.append(canonical);
  std::array<uint8_t, 32> digest;
  if (!BCRYPT_SUCCESS(BCryptHash(
          BCRYPT_SHA256_ALG_HANDLE, nullptr, 0,
          reinterpret_cast<PUCHAR>(scope.data()), static_cast<ULONG>(scope.size()),
          digest.data(), static_cast<ULONG>(digest.size())))) {
    return {};
  }
  return L"Darkwolf/Agent/v1/" + base::ASCIIToWide(base::HexEncode(digest));
}

}  // namespace

void AgentCredentials::Clear(std::string& key) {
  if (!key.empty()) {
    SecureZeroMemory(key.data(), key.size());
    key.clear();
  }
}

bool AgentCredentials::Read(std::string_view provider,
                            std::string_view endpoint,
                            std::string& key) {
  Clear(key);
  const std::wstring target = Target(provider, endpoint);
  PCREDENTIALW stored = nullptr;
  if (target.empty() ||
      !CredReadW(target.c_str(), CRED_TYPE_GENERIC, 0, &stored)) {
    return false;
  }
  if (stored->CredentialBlob) {
    if (stored->CredentialBlobSize <= CRED_MAX_CREDENTIAL_BLOB_SIZE) {
      key.assign(reinterpret_cast<const char*>(stored->CredentialBlob),
                 stored->CredentialBlobSize);
    }
    SecureZeroMemory(stored->CredentialBlob, stored->CredentialBlobSize);
  }
  CredFree(stored);
  if (!ValidKey(key)) {
    Clear(key);
    return false;
  }
  return true;
}

bool AgentCredentials::Save(std::string_view provider,
                            std::string_view endpoint,
                            std::string_view key) {
  if (!ValidKey(key)) {
    return false;
  }
  std::wstring target = Target(provider, endpoint);
  if (target.empty()) {
    return false;
  }
  std::array<BYTE, CRED_MAX_CREDENTIAL_BLOB_SIZE> blob;
  std::ranges::copy(key, blob.begin());
  CREDENTIALW credential = {};
  credential.Type = CRED_TYPE_GENERIC;
  credential.TargetName = target.data();
  credential.Persist = CRED_PERSIST_LOCAL_MACHINE;
  credential.CredentialBlobSize = static_cast<DWORD>(key.size());
  credential.CredentialBlob = blob.data();
  const bool saved = CredWriteW(&credential, 0) != FALSE;
  SecureZeroMemory(blob.data(), blob.size());
  return saved;
}

bool AgentCredentials::Delete(std::string_view provider,
                              std::string_view endpoint) {
  const std::wstring target = Target(provider, endpoint);
  if (target.empty()) {
    return false;
  }
  return CredDeleteW(target.c_str(), CRED_TYPE_GENERIC, 0) ||
         GetLastError() == ERROR_NOT_FOUND;
}

}  // namespace darkwolf
