import { mockImageUrl } from "../../platform/poc";

type CatalogCoverProps = {
  coverId: string;
  title: string;
};

export function CatalogCover({ coverId, title }: CatalogCoverProps) {
  if (!coverId) {
    return (
      <div
        className="catalog-cover-placeholder"
        role="img"
        aria-label={`${title} 封面待接入`}
      >
        封面待接入
      </div>
    );
  }

  return <img src={mockImageUrl(coverId)} alt={`${title} 封面`} />;
}
