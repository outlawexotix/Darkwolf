#include "darkwolf/browser/feature_flags.h"

#include <array>
#include <set>
#include <string_view>

#include "base/feature_list.h"
#include "base/test/scoped_feature_list.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace darkwolf {
namespace {

constexpr std::array<const base::Feature*, 9> kFeatures = {
    &kWorkspaceSnapshots, &kCommandPalette, &kTabSuggestions,
    &kPageInsights,      &kPortableWorkspaces, &kAgentCitations,
    &kAgentActions,      &kAgentActivity,      &kUsageDashboard,
};

TEST(DarkwolfFeatureFlagsTest, DefaultsAndNames) {
  base::test::ScopedFeatureList features;
  features.InitWithFeatures({}, {});
  std::set<std::string_view> names;
  for (const base::Feature* feature : kFeatures) {
    EXPECT_TRUE(base::FeatureList::IsEnabled(*feature));
    EXPECT_TRUE(names.insert(feature->name).second);
  }
}

TEST(DarkwolfFeatureFlagsTest, DisablingOneLeavesOthersEnabled) {
  for (const base::Feature* disabled : kFeatures) {
    base::test::ScopedFeatureList features;
    features.InitWithFeatures({}, {*disabled});
    for (const base::Feature* feature : kFeatures) {
      EXPECT_EQ(feature != disabled, base::FeatureList::IsEnabled(*feature));
    }
  }
}

}  // namespace
}  // namespace darkwolf
