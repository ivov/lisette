use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Token<'source> {
    pub kind: TokenKind,
    pub text: &'source str,
    pub byte_offset: u32,
    pub(crate) byte_length: u32,
}

impl Token<'_> {
    pub fn end_offset(self) -> u32 {
        self.byte_offset + self.byte_length
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TokenKind {
    Integer,
    Imaginary,
    String,
    RawString,
    FormatStringStart,
    FormatStringText,
    FormatStringInterpolationStart,
    FormatStringInterpolationEnd,
    FormatStringEnd,
    Char,
    Boolean,
    Float,
    Identifier,
    Comment,
    DocComment,
    FileComment,
    Shebang,
    Semicolon,
    LeftParen,
    RightParen,
    LeftSquareBracket,
    RightSquareBracket,
    LeftCurlyBrace,
    RightCurlyBrace,
    LeftAngleBracket,
    RightAngleBracket,
    Arrow,
    ArrowDouble,
    Equal,
    EqualDouble,
    NotEqual,
    GreaterThanOrEqual,
    LessThanOrEqual,
    Colon,
    Pipe,
    PipeDouble,
    Pipeline,
    Ampersand,
    AmpersandDouble,
    Plus,
    Minus,
    Star,
    Slash,
    PlusEqual,
    MinusEqual,
    StarEqual,
    SlashEqual,
    PercentEqual,
    AmpersandEqual,
    PipeEqual,
    CaretEqual,
    ShiftLeftEqual,  // <<=
    ShiftRightEqual, // >>=
    AndNotEqual,     // &^=
    Caret,
    Percent,
    Bang,
    QuestionMark,
    Dot,
    Comma,
    Hash,
    DotDot,
    DotDotEqual,
    Ellipsis,
    Backtick,
    ShiftLeft,  // <<
    ShiftRight, // >>
    AndNot,     // &^ - Short hand for `x & (^y)` in Go
    Function,
    Let,
    If,
    Else,
    Match,
    Enum,
    Struct,
    Type,
    Interface,
    Impl,
    Const,
    Var,
    Return,
    Defer,
    Import,
    Mut,
    Pub,
    For,
    In_,
    While,
    Loop,
    Break,
    Continue,
    Select,
    Task,
    Try,
    Recover,
    Assert,
    As,
    Directive,
    EOF,
    Placeholder,
    Error,
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use TokenKind::*;
        let s = match self {
            Integer => "integer",
            Imaginary => "imaginary",
            String => "string",
            RawString => "raw string",
            FormatStringStart => "format string",
            FormatStringText => "format string",
            FormatStringInterpolationStart => "`{`",
            FormatStringInterpolationEnd => "`}`",
            FormatStringEnd => "format string",
            Char => "rune",
            Boolean => "boolean",
            Float => "float",
            Identifier => "identifier",
            Comment => "comment",
            DocComment => "doc comment",
            FileComment => "file comment",
            Shebang => "shebang",
            Semicolon => "`;`",
            LeftParen => "`(`",
            RightParen => "`)`",
            LeftSquareBracket => "`[`",
            RightSquareBracket => "`]`",
            LeftCurlyBrace => "`{`",
            RightCurlyBrace => "`}`",
            LeftAngleBracket => "`<`",
            RightAngleBracket => "`>`",
            Arrow => "`->`",
            ArrowDouble => "`=>`",
            Equal => "`=`",
            EqualDouble => "`==`",
            NotEqual => "`!=`",
            GreaterThanOrEqual => "`>=`",
            LessThanOrEqual => "`<=`",
            Colon => "`:`",
            Pipe => "`|`",
            PipeDouble => "`||`",
            Pipeline => "`|>`",
            Ampersand => "`&`",
            AmpersandDouble => "`&&`",
            Plus => "`+`",
            Minus => "`-`",
            Star => "`*`",
            Slash => "`/`",
            PlusEqual => "`+=`",
            MinusEqual => "`-=`",
            StarEqual => "`*=`",
            SlashEqual => "`/=`",
            PercentEqual => "`%=`",
            AmpersandEqual => "`&=`",
            PipeEqual => "`|=`",
            CaretEqual => "`^=`",
            ShiftLeftEqual => "`<<=`",
            ShiftRightEqual => "`>>=`",
            AndNotEqual => "`&^=`",
            Caret => "`^`",
            Percent => "`%`",
            Bang => "`!`",
            QuestionMark => "`?`",
            Dot => "`.`",
            Comma => "`,`",
            Hash => "`#`",
            DotDot => "`..`",
            DotDotEqual => "`..=`",
            Ellipsis => "`...`",
            Backtick => "`` ` ``",
            ShiftLeft => "`<<`",
            ShiftRight => "`>>`",
            AndNot => "`&^`",
            Function => "`fn`",
            Let => "`let`",
            If => "`if`",
            Else => "`else`",
            Match => "`match`",
            Enum => "`enum`",
            Struct => "`struct`",
            Type => "`type`",
            Interface => "`interface`",
            Impl => "`impl`",
            Const => "`const`",
            Var => "`var`",
            Return => "`return`",
            Defer => "`defer`",
            Import => "`import`",
            Mut => "`mut`",
            Pub => "`pub`",
            For => "`for`",
            In_ => "`in`",
            While => "`while`",
            Loop => "`loop`",
            Break => "`break`",
            Continue => "`continue`",
            Select => "`select`",
            Task => "`task`",
            Try => "`try`",
            Recover => "`recover`",
            Assert => "`assert`",
            As => "`as`",
            Directive => "directive",
            EOF => "end of file",
            Placeholder => "placeholder",
            Error => "error",
        };
        write!(f, "{}", s)
    }
}

impl TokenKind {
    pub fn is_comment(self) -> bool {
        matches!(
            self,
            TokenKind::Comment | TokenKind::DocComment | TokenKind::FileComment
        )
    }

    pub(crate) fn from_keyword(s: &str) -> Option<Self> {
        use TokenKind::*;

        match s {
            "fn" => Some(Function),
            "let" => Some(Let),
            "if" => Some(If),
            "else" => Some(Else),
            "match" => Some(Match),
            "enum" => Some(Enum),
            "struct" => Some(Struct),
            "type" => Some(Type),
            "interface" => Some(Interface),
            "impl" => Some(Impl),
            "const" => Some(Const),
            "var" => Some(Var),
            "return" => Some(Return),
            "defer" => Some(Defer),
            "import" => Some(Import),
            "mut" => Some(Mut),
            "pub" => Some(Pub),
            "for" => Some(For),
            "in" => Some(In_),
            "while" => Some(While),
            "loop" => Some(Loop),
            "break" => Some(Break),
            "continue" => Some(Continue),
            "select" => Some(Select),
            "task" => Some(Task),
            "try" => Some(Try),
            "recover" => Some(Recover),
            "assert" => Some(Assert),
            "as" => Some(As),
            _ => None,
        }
    }

    pub(crate) fn is_keyword(&self) -> bool {
        use TokenKind::*;
        matches!(
            self,
            Function
                | Let
                | If
                | Else
                | Match
                | Enum
                | Struct
                | Type
                | Interface
                | Impl
                | Const
                | Var
                | Return
                | Defer
                | Import
                | Mut
                | Pub
                | For
                | In_
                | While
                | Loop
                | Break
                | Continue
                | Select
                | Task
                | Try
                | Recover
                | Assert
                | As
        )
    }

    pub(crate) fn from_three_char_symbol(c1: char, c2: char, c3: char) -> Option<Self> {
        match (c1, c2, c3) {
            ('.', '.', '=') => Some(TokenKind::DotDotEqual),
            ('.', '.', '.') => Some(TokenKind::Ellipsis),
            ('<', '<', '=') => Some(TokenKind::ShiftLeftEqual),
            ('>', '>', '=') => Some(TokenKind::ShiftRightEqual),
            ('&', '^', '=') => Some(TokenKind::AndNotEqual),
            _ => None,
        }
    }

    pub(crate) fn from_two_char_symbol(c1: char, c2: char) -> Option<Self> {
        use TokenKind::*;

        match (c1, c2) {
            ('-', '>') => Some(Arrow),
            ('=', '>') => Some(ArrowDouble),
            ('=', '=') => Some(EqualDouble),
            ('!', '=') => Some(NotEqual),
            ('>', '=') => Some(GreaterThanOrEqual),
            ('<', '=') => Some(LessThanOrEqual),
            ('|', '|') => Some(PipeDouble),
            ('|', '>') => Some(Pipeline),
            ('&', '&') => Some(AmpersandDouble),
            ('.', '.') => Some(DotDot),
            ('+', '=') => Some(PlusEqual),
            ('-', '=') => Some(MinusEqual),
            ('*', '=') => Some(StarEqual),
            ('/', '=') => Some(SlashEqual),
            ('%', '=') => Some(PercentEqual),
            ('&', '=') => Some(AmpersandEqual),
            ('|', '=') => Some(PipeEqual),
            ('^', '=') => Some(CaretEqual),
            ('&', '^') => Some(AndNot),
            ('<', '<') => Some(ShiftLeft),
            ('>', '>') => Some(ShiftRight),
            _ => None,
        }
    }

    pub(crate) fn from_one_char_symbol(c: char) -> Option<Self> {
        use TokenKind::*;

        match c {
            '(' => Some(LeftParen),
            ')' => Some(RightParen),
            '[' => Some(LeftSquareBracket),
            ']' => Some(RightSquareBracket),
            '{' => Some(LeftCurlyBrace),
            '}' => Some(RightCurlyBrace),
            '<' => Some(LeftAngleBracket),
            '>' => Some(RightAngleBracket),
            '=' => Some(Equal),
            ':' => Some(Colon),
            '|' => Some(Pipe),
            '&' => Some(Ampersand),
            '+' => Some(Plus),
            '-' => Some(Minus),
            '*' => Some(Star),
            '^' => Some(Caret),
            '%' => Some(Percent),
            '!' => Some(Bang),
            '?' => Some(QuestionMark),
            '.' => Some(Dot),
            ',' => Some(Comma),
            '#' => Some(Hash),
            _ => None,
        }
    }
}
