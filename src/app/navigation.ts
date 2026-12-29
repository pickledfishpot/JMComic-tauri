export interface AppNavigationItem {
  to: string;
  label: string;
  mobileLabel: string;
  shortLabel: string;
}

export const primaryNavigation: AppNavigationItem[] = [
  { to: "/library", label: "目录搜索", mobileLabel: "目录", shortLabel: "目" },
  { to: "/offline", label: "本地图库", mobileLabel: "图库", shortLabel: "库" },
  { to: "/favorites", label: "收藏", mobileLabel: "收藏", shortLabel: "藏" },
  { to: "/downloads", label: "下载", mobileLabel: "下载", shortLabel: "下" },
  {
    to: "/history",
    label: "最近阅读",
    mobileLabel: "最近",
    shortLabel: "近",
  },
  { to: "/settings", label: "设置", mobileLabel: "设置", shortLabel: "设" },
];
