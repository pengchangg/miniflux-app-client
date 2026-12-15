import { expect, test } from "@playwright/test";

test("web reading shell renders demo entries and switches to starred view", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Miniflux Reader" })).toBeVisible();
  await expect(page.getByRole("button", { name: /Miniflux v1 API 同步策略/ })).toBeVisible();

  await page.getByRole("button", { name: "收藏", exact: true }).first().click();
  await expect(
    page
      .getByRole("article", { name: "阅读面板" })
      .getByRole("heading", { name: "Miniflux v1 API 同步策略" }),
  ).toBeVisible();
});

test("reader keyboard shortcut marks the selected entry read and filters unread", async ({
  page,
}) => {
  await page.goto("/");
  const list = page.getByRole("list", { name: "文章列表" });
  await expect(list.getByRole("button").first()).toBeVisible();

  await page.keyboard.press("m");
  await expect(page.getByRole("button", { name: "标为未读" })).toBeVisible();

  await page.keyboard.press("g");
  await page.keyboard.press("u");
  await expect(page.getByRole("button", { name: "未读", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});
