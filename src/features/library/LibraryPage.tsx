import { PageHeader } from "../../shared/ui/PageHeader";

export function LibraryPage() {
  return (
    <div className="page-stack">
      <PageHeader
        eyebrow="Library"
        title="本地图库"
        description="正式图库功能将在后续业务切片中接入。"
      />
      <section className="empty-state">
        <h2>尚无本地内容</h2>
        <p>当前仅保留应用导航与布局，不包含真实漫画数据。</p>
      </section>
    </div>
  );
}
