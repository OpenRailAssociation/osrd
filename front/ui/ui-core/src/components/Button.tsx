import React, { type ButtonHTMLAttributes, type ReactNode } from 'react';

import cx from 'classnames';

type ButtonVariant = 'Normal' | 'Cancel' | 'Quiet' | 'Destructive' | 'Primary';
type ButtonSize = 'large' | 'medium' | 'small';

export type ButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'onClick' | 'disabled'> & {
  label: string;
  variant?: ButtonVariant;
  isLoading?: boolean;
  isDisabled?: boolean;
  leadingIcon?: ReactNode;
  counter?: number | null;
  size?: ButtonSize;
  testIdPrefix?: string;
  onClick: () => void;
};

const Button = ({
  label,
  variant = 'Primary',
  isLoading = false,
  isDisabled = false,
  leadingIcon = null,
  counter = null,
  size = 'large',
  onClick,
  testIdPrefix,
  ...btnAttrs
}: ButtonProps) => {
  const handleClick = () => {
    if (!isLoading && !isDisabled && onClick) {
      onClick();
    }
  };

  return (
    <button
      {...btnAttrs}
      className={cx(
        'ui-button flex items-center',
        btnAttrs.className,
        variant.toLowerCase(),
        size.toLowerCase(),
        {
          loading: isLoading,
        }
      )}
      data-testid={testIdPrefix}
      onClick={handleClick}
      disabled={isDisabled || isLoading}
    >
      {leadingIcon && <span className="leading-icon mr-2">{leadingIcon}</span>}
      {label}
      {counter !== null && <span className="counter ml-2">{counter}</span>}
    </button>
  );
};

export default Button;
