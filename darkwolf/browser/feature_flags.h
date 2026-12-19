#ifndef DARKWOLF_BROWSER_FEATURE_FLAGS_H_
#define DARKWOLF_BROWSER_FEATURE_FLAGS_H_

#include "base/feature.h"

namespace darkwolf {

// Browser-process release controls. See docs/FEATURE_FLAGS.md. These controls
// never grant access to a document, credential, or provider by themselves.
BASE_DECLARE_FEATURE(kWorkspaceSnapshots);
BASE_DECLARE_FEATURE(kCommandPalette);
BASE_DECLARE_FEATURE(kTabSuggestions);
BASE_DECLARE_FEATURE(kPageInsights);
BASE_DECLARE_FEATURE(kPortableWorkspaces);
BASE_DECLARE_FEATURE(kAgentCitations);
BASE_DECLARE_FEATURE(kAgentActions);
BASE_DECLARE_FEATURE(kAgentActivity);
BASE_DECLARE_FEATURE(kUsageDashboard);

}  // namespace darkwolf

#endif  // DARKWOLF_BROWSER_FEATURE_FLAGS_H_
