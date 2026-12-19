#include "darkwolf/browser/agent_oauth.h"

#include <windows.h>

#include <string>
#include <utility>

#include "base/base_paths.h"
#include "base/command_line.h"
#include "base/functional/bind.h"
#include "base/json/json_reader.h"
#include "base/path_service.h"
#include "base/process/launch.h"
#include "base/task/bind_post_task.h"
#include "base/task/thread_pool.h"
#include "base/win/scoped_handle.h"
#include "darkwolf/browser/agent_credentials.h"

namespace darkwolf {
namespace {

base::DictValue Failure() {
  base::DictValue result;
  result.Set("ok", false);
  return result;
}

// The helper emits at most two bounded JSON lines. Reading can block while the
// user completes sign-in, so it runs on a blocking-capable worker.
void ReadMessages(base::win::ScopedHandle pipe, AgentOAuth::Callback callback) {
  std::string pending;
  char buffer[4096];
  DWORD count = 0;
  while (ReadFile(pipe.Get(), buffer, sizeof(buffer), &count, nullptr) && count) {
    pending.append(buffer, count);
    SecureZeroMemory(buffer, sizeof(buffer));
    if (pending.size() > 65536) break;
    size_t end;
    while ((end = pending.find('\n')) != std::string::npos) {
      std::string line = pending.substr(0, end);
      pending.erase(0, end + 1);
      auto value = base::JSONReader::Read(line, base::JSON_PARSE_RFC);
      AgentCredentials::Clear(line);
      if (!value || !value->is_dict()) {
        AgentCredentials::Clear(pending);
        callback.Run(Failure());
        return;
      }
      auto result = std::move(*value).TakeDict();
      const bool terminal = !result.FindString("authorization_url");
      callback.Run(std::move(result));
      if (terminal) {
        AgentCredentials::Clear(pending);
        return;
      }
    }
  }
  AgentCredentials::Clear(pending);
  callback.Run(Failure());
}

const char* OperationName(AgentOAuth::Operation operation) {
  switch (operation) {
    case AgentOAuth::Operation::kLogin: return "login";
    case AgentOAuth::Operation::kAdd: return "add";
    case AgentOAuth::Operation::kSelect: return "select";
    case AgentOAuth::Operation::kStatus: return "status";
    case AgentOAuth::Operation::kLogout: return "logout";
    case AgentOAuth::Operation::kToken: return "token";
  }
  return "";
}

}  // namespace

AgentOAuth::AgentOAuth() = default;
AgentOAuth::~AgentOAuth() { Cancel(); }

void AgentOAuth::Start(const base::FilePath& state_dir, Operation operation,
                        Callback callback, const std::string& account_id) {
  StartHelper(state_dir, operation, std::move(callback), account_id, false, {});
}

void AgentOAuth::StartGoogle(const base::FilePath& state_dir, Operation operation,
                             Callback callback, const base::FilePath& client_config) {
  StartHelper(state_dir, operation, std::move(callback), {}, true, client_config);
}

void AgentOAuth::StartHelper(const base::FilePath& state_dir, Operation operation,
                              Callback callback, const std::string& account_id,
                              bool google, const base::FilePath& client_config) {
  Cancel();
  callback_ = std::move(callback);
  auto reply = base::BindPostTaskToCurrentDefault(base::BindRepeating(
      &AgentOAuth::OnMessage, weak_factory_.GetWeakPtr()));
  base::FilePath directory;
  HANDLE read_raw = nullptr, write_raw = nullptr;
  SECURITY_ATTRIBUTES attributes{sizeof(attributes), nullptr, TRUE};
  if (!state_dir.IsAbsolute() ||
      (google && (operation == Operation::kAdd || operation == Operation::kSelect ||
                  (operation == Operation::kLogin && !client_config.IsAbsolute()))) ||
      !base::PathService::Get(base::DIR_EXE, &directory) ||
      !CreatePipe(&read_raw, &write_raw, &attributes, 0)) {
    reply.Run(Failure());
    return;
  }
  base::win::ScopedHandle read(read_raw), write(write_raw);
  base::win::ScopedHandle null_handle(CreateFileW(
      L"NUL", GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
      &attributes, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
  if (!null_handle.is_valid() || !SetHandleInformation(read.Get(), HANDLE_FLAG_INHERIT, 0)) {
    reply.Run(Failure());
    return;
  }
  base::CommandLine command(directory.Append(google ? FILE_PATH_LITERAL("darkwolf-google-auth.exe")
                                                    : FILE_PATH_LITERAL("darkwolf-chatgpt-auth.exe")));
  command.AppendArg(OperationName(operation));
  command.AppendArg("--state-dir");
  command.AppendArgPath(state_dir);
  if (operation == Operation::kSelect) {
    command.AppendArg("--account");
    command.AppendArg(account_id);
  }
  if (google && operation == Operation::kLogin) {
    command.AppendArg("--client-config");
    command.AppendArgPath(client_config);
  }
  base::LaunchOptions options;
  options.start_hidden = true;
  options.stdin_handle = null_handle.Get();
  options.stdout_handle = write.Get();
  options.stderr_handle = null_handle.Get();
  options.handles_to_inherit = {null_handle.Get(), write.Get()};
  process_ = base::LaunchProcess(command, options);
  write.Close();
  if (!process_.IsValid()) {
    reply.Run(Failure());
    return;
  }
  base::ThreadPool::PostTask(FROM_HERE, {base::MayBlock(), base::TaskPriority::USER_VISIBLE},
      base::BindOnce(&ReadMessages, std::move(read), std::move(reply)));
}

void AgentOAuth::OnMessage(base::DictValue message) {
  if (!message.FindString("authorization_url")) process_.Close();
  auto callback = callback_;
  if (callback) callback.Run(std::move(message));
}

void AgentOAuth::Cancel() {
  weak_factory_.InvalidateWeakPtrs();
  callback_.Reset();
  if (process_.IsValid()) {
    process_.Terminate(1, false);
    process_.Close();
  }
}

}  // namespace darkwolf
