import cx from 'classnames';

export type StdcmCardProps = {
  name?: string;
  tip?: 'bottom' | 'right' | undefined;
  disabled?: boolean;
  title?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
  testIdPrefix?: string;
};

const StdcmCard = ({
  name,
  tip = undefined,
  disabled = false,
  title,
  children,
  className = '',
  testIdPrefix,
}: StdcmCardProps) => (
  <div
    data-testid={testIdPrefix}
    className={cx(
      'stdcm-card',
      {
        [`tip-${tip}`]: tip,
        disabled,
      },
      `${className}-wrapper`
    )}
  >
    {name && (
      <div
        className={cx(
          'stdcm-card__header',
          'd-flex',
          'justify-content-between',
          'align-items-center'
        )}
      >
        <span className="stdcm-consist-title">{name}</span>
        {title}
      </div>
    )}
    <div
      data-testid={testIdPrefix ? `${testIdPrefix}-card-body` : undefined}
      className={cx('stdcm-card__body', className)}
    >
      {children}
    </div>
  </div>
);

export default StdcmCard;
