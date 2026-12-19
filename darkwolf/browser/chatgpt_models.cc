#include "darkwolf/browser/chatgpt_models.h"

#include <algorithm>
#include <set>
#include <utility>

#include "base/functional/bind.h"
#include "base/json/json_reader.h"
#include "base/strings/string_util.h"
#include "base/time/time.h"
#include "darkwolf/browser/agent_credentials.h"
#include "net/base/net_errors.h"
#include "net/traffic_annotation/network_traffic_annotation.h"
#include "services/network/public/cpp/resource_request.h"
#include "services/network/public/cpp/shared_url_loader_factory.h"
#include "services/network/public/cpp/simple_url_loader.h"
#include "services/network/public/mojom/fetch_api.mojom.h"
#include "url/gurl.h"

namespace darkwolf {
namespace {

constexpr size_t kCatalogLimit = 1024 * 1024;
constexpr size_t kTokenLimit = 32768;
constexpr size_t kModelFieldLimit = 200;

constexpr net::NetworkTrafficAnnotationTag kModelsTrafficAnnotation =
    net::DefineNetworkTrafficAnnotation("darkwolf_chatgpt_model_catalog", R"(
      semantics {
        sender: "Darkwolf ChatGPT model picker"
        description: "Retrieves the available model catalog for a signed-in ChatGPT account."
        trigger: "The user signs in or refreshes the ChatGPT subscription model picker."
        data: "The ChatGPT OAuth access token in the Authorization header."
        destination: OTHER
      }
      policy {
        cookies_allowed: NO
        setting: "The user chooses to sign in to ChatGPT in Darkwolf."
        policy_exception_justification: "This optional Darkwolf feature has no enterprise policy yet."
      })");

bool IsValidToken(const std::string& token) {
  return !token.empty() && token.size() <= kTokenLimit &&
         std::all_of(token.begin(), token.end(), [](unsigned char c) {
           return c >= 33 && c <= 126;
         });
}

bool IsValidField(const std::string& field) {
  return !field.empty() && field.size() <= kModelFieldLimit &&
         !base::TrimWhitespaceASCII(field, base::TRIM_ALL).empty() &&
         std::none_of(field.begin(), field.end(), [](unsigned char c) {
           return c < 32 || c == 127;
         });
}

std::vector<ChatGptModel> ParseModels(const std::string& body) {
  auto catalog = base::JSONReader::ReadDict(body, base::JSON_PARSE_RFC);
  const auto* models = catalog ? catalog->FindList("models") : nullptr;
  if (!models) return {};

  std::vector<ChatGptModel> result;
  std::set<std::string> seen;
  for (const auto& entry : *models) {
    const auto* model = entry.GetIfDict();
    const auto* visibility = model ? model->FindString("visibility") : nullptr;
    if (!visibility || *visibility != "list") continue;
    const auto* slug = model->FindString("slug");
    const auto* name = model->FindString("display_name");
    // Reject an incomplete visible listing as a whole.
    if (!slug || !name || !IsValidField(*slug) || !IsValidField(*name)) {
      return {};
    }
    if (seen.insert(*slug).second) result.push_back({*slug, *name});
  }
  return result;
}

}  // namespace

ChatGptModelsFetcher::ChatGptModelsFetcher(
    scoped_refptr<network::SharedURLLoaderFactory> factory)
    : factory_(std::move(factory)) {}

ChatGptModelsFetcher::~ChatGptModelsFetcher() = default;

void ChatGptModelsFetcher::Fetch(std::string access_token, Callback callback) {
  weak_factory_.InvalidateWeakPtrs();
  loader_.reset();
  if (!callback || !factory_ || !IsValidToken(access_token)) {
    AgentCredentials::Clear(access_token);
    if (callback) std::move(callback).Run({});
    return;
  }

  auto request = std::make_unique<network::ResourceRequest>();
  request->url = GURL("https://api.openai.com/v1/models");
  request->method = "GET";
  request->credentials_mode = network::mojom::CredentialsMode::kOmit;
  request->redirect_mode = network::mojom::RedirectMode::kError;
  request->headers.SetHeader("Accept", "application/json");
  std::string bearer = "Bearer ";
  bearer.append(access_token);
  request->headers.SetHeader("Authorization", bearer);
  AgentCredentials::Clear(access_token);
  AgentCredentials::Clear(bearer);

  loader_ = network::SimpleURLLoader::Create(std::move(request),
                                              kModelsTrafficAnnotation);
  loader_->SetTimeoutDuration(base::Seconds(20));
  loader_->DownloadToString(
      factory_.get(),
      base::BindOnce(&ChatGptModelsFetcher::OnDownloaded,
                     weak_factory_.GetWeakPtr(), std::move(callback)),
      kCatalogLimit);
}

void ChatGptModelsFetcher::OnDownloaded(Callback callback,
                                        std::optional<std::string> body) {
  std::vector<ChatGptModel> models;
  if (loader_ && loader_->NetError() == net::OK && body) {
    models = ParseModels(*body);
  }
  loader_.reset();
  std::move(callback).Run(std::move(models));
}

}  // namespace darkwolf
