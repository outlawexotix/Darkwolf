#ifndef DARKWOLF_BROWSER_CHATGPT_MODELS_H_
#define DARKWOLF_BROWSER_CHATGPT_MODELS_H_

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/ref_counted.h"
#include "base/memory/weak_ptr.h"

namespace network {
class SharedURLLoaderFactory;
class SimpleURLLoader;
}  // namespace network

namespace darkwolf {

struct ChatGptModel {
  std::string slug;
  std::string display_name;
};

// Fetches the model picker catalog using a ChatGPT subscription access token.
// Must be used on the factory's sequence. Destruction or a subsequent Fetch
// cancels the pending request and its callback.
class ChatGptModelsFetcher {
 public:
  using Callback = base::OnceCallback<void(std::vector<ChatGptModel>)>;

  explicit ChatGptModelsFetcher(
      scoped_refptr<network::SharedURLLoaderFactory> factory);
  ~ChatGptModelsFetcher();

  // The token is consumed and cleared after it is added to the request.
  // An empty result indicates a failed request or an empty catalog. Invalid
  // arguments may invoke the callback synchronously.
  void Fetch(std::string access_token, Callback callback);

 private:
  void OnDownloaded(Callback callback, std::optional<std::string> body);

  scoped_refptr<network::SharedURLLoaderFactory> factory_;
  std::unique_ptr<network::SimpleURLLoader> loader_;
  base::WeakPtrFactory<ChatGptModelsFetcher> weak_factory_{this};
};

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_CHATGPT_MODELS_H_
