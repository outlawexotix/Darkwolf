#include "darkwolf/browser/feature_flags.h"

namespace darkwolf {

BASE_FEATURE(kWorkspaceSnapshots, "DarkwolfWorkspaceSnapshots",
             base::FEATURE_ENABLED_BY_DEFAULT);
BASE_FEATURE(kCommandPalette, "DarkwolfCommandPalette",
             base::FEATURE_ENABLED_BY_DEFAULT);
BASE_FEATURE(kTabSuggestions, "DarkwolfTabSuggestions",
             base::FEATURE_ENABLED_BY_DEFAULT);
BASE_FEATURE(kPageInsights, "DarkwolfPageInsights",
             base::FEATURE_ENABLED_BY_DEFAULT);
BASE_FEATURE(kPortableWorkspaces, "DarkwolfPortableWorkspaces",
             base::FEATURE_ENABLED_BY_DEFAULT);
BASE_FEATURE(kAgentCitations, "DarkwolfAgentCitations",
             base::FEATURE_ENABLED_BY_DEFAULT);
BASE_FEATURE(kAgentActions, "DarkwolfAgentActions",
             base::FEATURE_ENABLED_BY_DEFAULT);
BASE_FEATURE(kAgentActivity, "DarkwolfAgentActivity",
             base::FEATURE_ENABLED_BY_DEFAULT);
BASE_FEATURE(kUsageDashboard, "DarkwolfUsageDashboard",
             base::FEATURE_ENABLED_BY_DEFAULT);

}  // namespace darkwolf
