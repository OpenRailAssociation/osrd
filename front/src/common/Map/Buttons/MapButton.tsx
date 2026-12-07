import { type ReactNode } from 'react';

type MapButtonProps = {
  onClick: () => void;
  isNewButton: boolean;
  icon: ReactNode;
  tooltip: string;
  extraClasses?: string;
  testIdPrefix?: string;
};

const MapButton = ({
  onClick,
  isNewButton,
  icon,
  tooltip,
  extraClasses = '',
  testIdPrefix,
}: MapButtonProps) => (
  <button
    type="button"
    className={`${isNewButton ? 'new-btn-map' : 'btn-rounded btn-rounded-white'} ${extraClasses}`}
    onClick={onClick}
    title={tooltip}
    data-testid={testIdPrefix}
  >
    <span className="sr-only">{tooltip}</span>
    {icon}
  </button>
);

export default MapButton;
