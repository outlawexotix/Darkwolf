#include "darkwolf/browser/workspace_snapshot.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace darkwolf {
namespace {

TEST(WorkspaceSnapshotTest, StripsSensitiveUrlComponents) {
  EXPECT_EQ(SnapshotUrl("https://alice:secret@example.com/path?token=secret#key"),
            "https://example.com/path");
  EXPECT_EQ(SnapshotUrl("https://alice:secret@example.com/path?q=search#part",
                        false),
            "https://example.com/path?q=search#part");
  EXPECT_FALSE(SnapshotUrl("file:///C:/private.txt"));
  EXPECT_FALSE(SnapshotUrl("chrome://settings/"));
  EXPECT_FALSE(SnapshotUrl("javascript:alert(1)"));
  EXPECT_FALSE(SnapshotUrl("not a URL"));
}

TEST(WorkspaceSnapshotTest, RoundTripsWorkspace) {
  WorkspaceSnapshot input;
  input.name = "Research";
  input.groups.push_back({"Sources", 2});
  input.tabs.push_back({"https://example.com/a?q=private", 0, true});
  input.tabs.push_back({"https://example.org/", -1, false});
  input.active_tab = 1;
  input.orbit_group = 0;
  input.compare = true;
  auto output = ParseSnapshot(SerializeSnapshot(input));
  ASSERT_TRUE(output);
  ASSERT_EQ(output->tabs.size(), 2u);
  ASSERT_EQ(output->groups.size(), 1u);
  EXPECT_EQ(output->tabs[0].url, "https://example.com/a");
  EXPECT_EQ(output->tabs[0].group, 0);
  EXPECT_TRUE(output->tabs[0].agent_pinned);
  EXPECT_EQ(output->groups[0].title, "Sources");
  EXPECT_EQ(output->active_tab, 1);
  EXPECT_EQ(output->orbit_group, 0);
  EXPECT_TRUE(output->compare);
  EXPECT_EQ(ParseSnapshots(SerializeSnapshots({input})).size(), 1u);
  auto local = ParseSnapshots(SerializeSnapshots({input}));
  ASSERT_EQ(local.size(), 1u);
  EXPECT_EQ(local[0].tabs[0].url, "https://example.com/a?q=private");
}

TEST(WorkspaceSnapshotTest, RejectsUntrustedImports) {
  EXPECT_FALSE(ParseSnapshot("{"));
  EXPECT_FALSE(ParseSnapshot(R"({"version":2,"tabs":[],"groups":[]})"));
  EXPECT_FALSE(ParseSnapshot(
      R"({"version":1,"tabs":[{"url":"file:///secret"}],"groups":[]})"));
  auto output = ParseSnapshot(
      R"({"version":1,"tabs":[{"url":"https://example.com/","group":42}],)"
      R"("groups":[],"active_tab":100,"orbit_group":99})");
  ASSERT_TRUE(output);
  EXPECT_EQ(output->tabs[0].group, -1);
  EXPECT_EQ(output->active_tab, 0);
  EXPECT_EQ(output->orbit_group, -1);
}

TEST(WorkspaceSnapshotTest, TruncatesNamesAtUtf8Boundaries) {
  WorkspaceSnapshot input;
  input.name = std::string(79, 'a') + "🐺";
  input.groups.push_back({input.name, 0});
  input.tabs.push_back({"https://example.com/", 0, false});
  auto output = ParseSnapshot(SerializeSnapshot(input));
  ASSERT_TRUE(output);
  EXPECT_EQ(output->name, std::string(79, 'a'));
  EXPECT_EQ(output->groups[0].title, output->name);
}

}  // namespace
}  // namespace darkwolf
