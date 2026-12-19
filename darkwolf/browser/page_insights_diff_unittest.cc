#include "darkwolf/browser/page_insights_diff.h"

#include <string>

#include "testing/gtest/include/gtest/gtest.h"

namespace darkwolf {
namespace {

TEST(PageInsightsDiffTest, IgnoresWhitespaceWithinLines) {
  const auto diff = DiffPageText("  Hello\t world  \r\n\nNext\n", "Hello world\nNext");
  EXPECT_EQ(0u, diff.added);
  EXPECT_EQ(0u, diff.removed);
  EXPECT_EQ("No text differences.", diff.formatted);
}

TEST(PageInsightsDiffTest, ShowsChangesAndContext) {
  const auto diff = DiffPageText("Header\nOld value\nFooter\n",
                                 "Header\nNew value\nFooter\n");
  EXPECT_EQ(1u, diff.added);
  EXPECT_EQ(1u, diff.removed);
  EXPECT_NE(std::string::npos, diff.formatted.find("- Old value\n"));
  EXPECT_NE(std::string::npos, diff.formatted.find("+ New value\n"));
  EXPECT_NE(std::string::npos, diff.formatted.find("  Header\n"));
  EXPECT_NE(std::string::npos, diff.formatted.find("  Footer\n"));
}

TEST(PageInsightsDiffTest, EmptyAndUnicodePages) {
  const auto added = DiffPageText("", "🐺\nCafé\n");
  EXPECT_EQ(2u, added.added);
  EXPECT_EQ(0u, added.removed);
  EXPECT_NE(std::string::npos, added.formatted.find("🐺"));
  const auto removed = DiffPageText("🐺\nCafé\n", "");
  EXPECT_EQ(0u, removed.added);
  EXPECT_EQ(2u, removed.removed);
}

TEST(PageInsightsDiffTest, BoundsDisplayedChanges) {
  std::string before, after;
  for (int i = 0; i < 250; ++i) {
    before += "old " + std::to_string(i) + "\n";
    after += "new " + std::to_string(i) + "\n";
  }
  const auto diff = DiffPageText(before, after);
  EXPECT_GT(diff.added, 0u);
  EXPECT_GT(diff.removed, 0u);
  EXPECT_NE(std::string::npos, diff.formatted.find("Additional changes omitted"));
}

}  // namespace
}  // namespace darkwolf
