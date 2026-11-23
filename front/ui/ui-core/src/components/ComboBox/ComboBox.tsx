import React, {
  type ChangeEventHandler,
  type FocusEventHandler,
  type KeyboardEventHandler,
  type ReactNode,
  useMemo,
  useRef,
  useState,
  useCallback,
} from 'react';

import { ChevronDown, XCircle } from '@osrd-project/ui-icons';
import cx from 'classnames';

import useOutsideClick from '../../hooks/useOutsideClick';
import Input, { type InputProps } from '../Input';

export type ComboBoxProps<T> = Omit<InputProps, 'value' | 'onChange'> & {
  value?: T;
  suggestions: Array<T>;
  customLabel?: ReactNode;
  numberOfSuggestionsToShow?: number;
  getSuggestionLabel: (option: T) => string;
  onSelectSuggestion: (option: T | undefined) => void;
  resetSuggestions: () => void;
  testIdPrefix?: string;
  renderListElementComponent?: (params: {
    suggestion: T;
    index: number;
    isActive: boolean;
    isSelected: boolean;
  }) => ReactNode;
  renderFooterItem?: () => ReactNode;
  onChange: (inputValue: string) => void;

  allowCustomValue?: boolean;
  onAddCustomValue?: (value: string) => void;
  addCustomValueLabel?: string;

  emptyValue?: T;
};

/**
 * ComboBox component
 *
 * You can use the hook useDefaultComboBox to get the default behavior.
 * See the stories.
 *
 * When `allowCustomValue` is true, an option appears at the bottom of the dropdown
 * when the typed value doesn't match any existing suggestion.
 * Defocusing without selecting cancels the input.
 *
 * When `emptyValue` is given (ex: a "None" option), it is displayed when there is no value,
 * so the field is never left empty. The clear icon on a real value goes back to `emptyValue`.
 */
const ComboBox = <T,>({
  suggestions,
  customLabel,
  numberOfSuggestionsToShow = 5,
  value,
  small,
  getSuggestionLabel,
  onChange,
  onSelectSuggestion,
  resetSuggestions,
  testIdPrefix,
  renderListElementComponent,
  renderFooterItem,
  allowCustomValue = false,
  onAddCustomValue,
  addCustomValueLabel,
  emptyValue,
  ...inputProps
}: ComboBoxProps<T>) => {
  const [activeSuggestionIndex, setActiveSuggestionIndex] = useState(-1);
  const displayedValue = value ?? emptyValue;
  const suggestionLabel = displayedValue ? getSuggestionLabel(displayedValue) : '';
  const [inputValue, setInputValue] = useState(suggestionLabel);

  const [prevSuggestionLabel, setPrevSuggestionLabel] = useState(suggestionLabel);
  if (suggestionLabel !== prevSuggestionLabel) {
    setPrevSuggestionLabel(suggestionLabel);
    setInputValue(suggestionLabel);
  }

  const [isInputFocused, setIsInputFocused] = useState(false);
  const suggestionRefs = useRef<(HTMLLIElement | null)[]>([]);

  const inputRef = useRef<HTMLInputElement>(null);
  const wrapperRef = useRef<HTMLInputElement>(null);

  const removeFocus = useCallback(() => {
    setIsInputFocused(false);
    setActiveSuggestionIndex(-1);
    setTimeout(() => {
      inputRef.current?.blur();
    }, 0);
    resetSuggestions();
  }, [resetSuggestions]);

  const closeSuggestions = useCallback(() => {
    setInputValue(displayedValue ? getSuggestionLabel(displayedValue) : '');
    removeFocus();
  }, [displayedValue, getSuggestionLabel, removeFocus]);

  const focusInput = useCallback(() => {
    if (isInputFocused) {
      closeSuggestions();
    } else {
      inputRef.current?.focus();
    }
  }, [inputRef, isInputFocused, closeSuggestions]);

  const normalizedInputValue = useMemo(() => inputValue.trim().toLowerCase(), [inputValue]);

  const suggestionsByLabel = useMemo(() => {
    const map = new Map<string, T>();
    for (const suggestion of suggestions) {
      map.set(getSuggestionLabel(suggestion).trim().toLowerCase(), suggestion);
    }
    return map;
  }, [suggestions, getSuggestionLabel]);

  const showAddCustomValue = useMemo(() => {
    if (!allowCustomValue || !normalizedInputValue) return false;

    return !suggestionsByLabel.has(normalizedInputValue);
  }, [allowCustomValue, normalizedInputValue, suggestionsByLabel]);

  const showSuggestions = useMemo(
    () => isInputFocused && (suggestions.length > 0 || showAddCustomValue) && !inputProps.disabled,
    [isInputFocused, suggestions.length, showAddCustomValue, inputProps.disabled]
  );

  // behavior
  const handleInputChange: ChangeEventHandler<HTMLInputElement> = (e) => {
    onChange?.(e.currentTarget.value);
    setInputValue(e.currentTarget.value);
  };

  const selectSuggestion = (selectedSuggestion: T) => {
    onSelectSuggestion(selectedSuggestion);
    setInputValue(getSuggestionLabel(selectedSuggestion));
    removeFocus();
  };

  const confirmCustomValue = () => {
    const trimmed = inputValue.trim();
    if (!trimmed) return;
    onAddCustomValue?.(trimmed);
    removeFocus();
  };

  const onFieldBlur = () => {
    const exactSuggestion = suggestionsByLabel.get(normalizedInputValue);
    if (activeSuggestionIndex === -1 && !showAddCustomValue) {
      if (normalizedInputValue === '') {
        onSelectSuggestion(undefined);
      } else if (exactSuggestion) {
        onSelectSuggestion(exactSuggestion);
      } else {
        onAddCustomValue?.(inputValue);
      }
    }
    closeSuggestions();
  };

  const totalItems = suggestions.length + (showAddCustomValue ? 1 : 0);
  const customValueIndex = showAddCustomValue ? suggestions.length : -1;

  const handleKeyDown: KeyboardEventHandler<HTMLInputElement> = (e) => {
    const confirmSelected = () => {
      if (showAddCustomValue && activeSuggestionIndex === customValueIndex) {
        confirmCustomValue();
      }

      const suggestion = suggestions.at(activeSuggestionIndex);
      if (suggestion) {
        selectSuggestion(suggestion);
      }
    };

    switch (e.key) {
      case 'ArrowDown': {
        setActiveSuggestionIndex((prev) => {
          const newIndex = prev < totalItems - 1 ? prev + 1 : prev;
          suggestionRefs.current[newIndex]?.scrollIntoView({ block: 'nearest' });
          return newIndex;
        });
        break;
      }
      case 'ArrowUp': {
        setActiveSuggestionIndex((prev) => {
          const newIndex = prev > 0 ? prev - 1 : prev;
          suggestionRefs.current[newIndex]?.scrollIntoView({ block: 'nearest' });
          return newIndex;
        });
        break;
      }
      case 'Enter': {
        e.preventDefault();

        if (activeSuggestionIndex >= 0) {
          confirmSelected();
        } else {
          // No item selected

          const exactSuggestion = suggestionsByLabel.get(normalizedInputValue);
          if (exactSuggestion) {
            selectSuggestion(exactSuggestion);
          } else if (showAddCustomValue) {
            confirmCustomValue();
          } else {
            onAddCustomValue?.(inputValue);
          }
        }
        break;
      }
      case 'Tab': {
        if (activeSuggestionIndex >= 0) {
          confirmSelected();
        }
        onFieldBlur();

        break;
      }
      case 'Escape': {
        onFieldBlur();
        break;
      }
      default:
        break;
    }
  };

  const handleInputFocus: FocusEventHandler<HTMLInputElement> = (e) => {
    e.stopPropagation();
    setIsInputFocused(true);
  };

  const clearInput = useCallback(() => {
    // A real value is selected: the clear icon goes back to emptyValue
    if (emptyValue && value) {
      onSelectSuggestion(undefined);
      resetSuggestions();
      return;
    }
    setInputValue('');
    onChange?.('');
    resetSuggestions();
    setIsInputFocused(true);
    inputRef.current?.focus();
  }, [emptyValue, value, onSelectSuggestion, resetSuggestions, onChange]);

  useOutsideClick(showSuggestions || isInputFocused ? wrapperRef : null, onFieldBlur, {
    blockOutsideClick: showSuggestions,
  });

  const inputIcons = useMemo(() => {
    if (inputProps.readOnly || inputProps.disabled) return undefined;
    return [
      // Conditionally include the clear icon only when input is not empty
      ...(inputValue
        ? [
            {
              icon: <XCircle variant="fill" />,
              action: clearInput,
              className: 'clear-icon',
              testIdPrefix: 'clear-icon',
            },
          ]
        : []),
      // chevron of the select
      {
        icon: <ChevronDown size={small ? 'sm' : 'lg'} />,
        action: focusInput,
        className: cx('chevron-icon', {
          disabled: inputProps.disabled,
          open: isInputFocused,
        }),
      },
    ];
  }, [
    inputProps.readOnly,
    inputProps.disabled,
    clearInput,
    inputValue,
    small,
    focusInput,
    isInputFocused,
  ]);

  return (
    <div
      data-testid={testIdPrefix ? testIdPrefix : undefined}
      className="ui-combo-box"
      style={{ '--number-of-suggestions': numberOfSuggestionsToShow } as React.CSSProperties}
      ref={wrapperRef}
    >
      {customLabel && <label htmlFor={inputProps.id}>{customLabel}</label>}
      <Input
        testIdPrefix={inputProps.id}
        {...inputProps}
        ref={inputRef}
        value={inputValue}
        onChange={handleInputChange}
        onKeyDown={handleKeyDown}
        onFocus={handleInputFocus}
        withIcons={inputIcons}
        small={small}
      />
      {showSuggestions && (
        <ul
          className="suggestions-list"
          data-testid={testIdPrefix ? `${testIdPrefix}-list` : undefined}
          onMouseLeave={() => setActiveSuggestionIndex(-1)}
          tabIndex={-1}
        >
          {suggestions.map((suggestion, index) => (
            <li
              ref={(el) => {
                if (suggestionRefs) {
                  suggestionRefs.current[index] = el;
                }
              }}
              key={`${getSuggestionLabel(suggestion)}-${index}`}
              data-testid={testIdPrefix ? `${testIdPrefix}-item` : undefined}
              className={cx('suggestion-item', {
                active: index === activeSuggestionIndex,
                selected:
                  displayedValue &&
                  getSuggestionLabel(displayedValue) === getSuggestionLabel(suggestion),
                small,
                'suggestion-item--custom': renderListElementComponent,
              })}
              onClick={() => selectSuggestion(suggestion)}
              onMouseEnter={() => setActiveSuggestionIndex(index)}
            >
              {renderListElementComponent
                ? renderListElementComponent({
                    suggestion,
                    index,
                    isActive: index === activeSuggestionIndex,
                    isSelected:
                      !!displayedValue &&
                      getSuggestionLabel(displayedValue) === getSuggestionLabel(suggestion),
                  })
                : getSuggestionLabel(suggestion)}
            </li>
          ))}

          {showAddCustomValue && (
            <li
              ref={(el) => {
                suggestionRefs.current[suggestions.length] = el;
              }}
              className={cx('suggestion-item', 'suggestion-item--add-custom', {
                active: activeSuggestionIndex === customValueIndex,
                small,
              })}
              onClick={confirmCustomValue}
              onMouseEnter={() => setActiveSuggestionIndex(customValueIndex)}
              onMouseDown={(e) => e.preventDefault()}
              data-testid={testIdPrefix ? `${testIdPrefix}-add-custom` : undefined}
            >
              {addCustomValueLabel ?? `Add "${inputValue.trim()}"`}
            </li>
          )}

          {renderFooterItem && renderFooterItem()}
        </ul>
      )}
    </div>
  );
};

export default ComboBox;
