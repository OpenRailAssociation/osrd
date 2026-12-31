export const isCursorSurroundedBySpace = (text: string, cursorPosition: number) =>
  (text[cursorPosition - 1] === ' ' &&
    (text[cursorPosition] === ' ' || cursorPosition === text.length)) ||
  (text[cursorPosition - 1] === ' ' && text[cursorPosition].match(/\S/));

export const findCurrentWord = (text: string, cursorPosition: number) => {
  let cumulativeLength = 0;
  const words = text.split(' ');

  return words.find((word: string, index: number) => {
    cumulativeLength += word.length + (index < words.length - 1 ? 1 : 0);
    return cursorPosition <= cumulativeLength;
  });
};

export const replaceCurrentWord = (
  inputText: string,
  cursorPosition: number,
  replacement: string
): [newInputText: string, newCursorPosition: number] => {
  const currentWord = findCurrentWord(inputText, cursorPosition) || '';
  let newText;
  let newCursorPosition;

  if (currentWord.length > 0) {
    newText = `${inputText.substring(0, cursorPosition - currentWord.length)}${replacement} ${inputText.substring(cursorPosition)}`;
    newCursorPosition = cursorPosition - currentWord.length + replacement.length + 1;
  } else {
    newText = inputText + ' ';
    newCursorPosition = inputText.length + 1;
  }

  return [newText, newCursorPosition];
};
