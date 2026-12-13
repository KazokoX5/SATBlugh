use std::{mem, vec};

use thiserror::Error;

#[derive(Debug)]
pub struct DimacsFormat {
    pub number_variables: u32,
    pub number_clauses: u32,
    pub clauses: Vec<Vec<i32>>,
}

#[derive(Debug, Error)]
pub enum DimacsError {
    #[error("missing `p cnf` header")]
    MissingHeader,

    #[error("line {line}: malformed header")]
    BadHeader { line: usize },

    #[error("line {line}: Invalid Literal `{token}`")]
    BadLiteral { line: usize, token: String },

    #[error("line {line}: Error due to this line")]
    BadLine { line: usize },

    #[error("line {line}: Invalid {literal} exceeds {max}")]
    VarOutOfRange { line: usize, literal: i32, max: u32 },
}

impl DimacsFormat {
    pub fn parse_from_text(content: &str) -> Result<Self, DimacsError> {
        let lines = content.lines();

        let mut instance: DimacsFormat = DimacsFormat {
            number_variables: 0,
            number_clauses: 0,
            clauses: vec![],
        };

        let mut current_clause: Vec<i32> = vec![];
        let mut found_header = false;
        for (index, line) in lines.enumerate() {
            match line.chars().nth(0) {
                Some(c) => {
                    if c == 'c' {
                        continue;
                    }
                    if c == 'p' && !found_header {
                        let pieces: Vec<&str> = line.split_whitespace().collect();

                        if pieces.len() != 4 || pieces[1] != "cnf" {
                            return Err(DimacsError::BadHeader { line: index + 1 });
                        }

                        instance.number_variables =
                            pieces[2].parse().map_err(|_| DimacsError::BadHeader {
                                line: index + 1,
                            })?;

                        instance.number_clauses =
                            pieces[3].parse().map_err(|_| DimacsError::BadHeader {
                                line: index + 1,
                            })?;
                        found_header = true;
                        continue;
                    }
                    if c == 'p' && found_header {
                        return Err(DimacsError::BadHeader { line: index + 1 });
                    }

                    if c == '%' {
                        break;
                    }
                }
                None => continue,
            }


            for token in line.split_whitespace() {
                if !found_header {
                    // We don't start parsing any clauses until we find a header
                    return Err(DimacsError::MissingHeader);
                }

                let literal: i32 = token.parse().map_err(|_| DimacsError::BadLiteral {
                    line: index + 1,
                    token: token.into(),
                })?;

                if literal == 0 {
                    instance.clauses.push(mem::take(&mut current_clause));
                } else if literal.unsigned_abs() > instance.number_variables {
                    return Err(DimacsError::VarOutOfRange {
                        line: index + 1,
                        literal,
                        max: instance.number_variables,
                    });
                } else {
                    current_clause.push(literal);
                }
            }
        }

        if !found_header {
            return Err(DimacsError::MissingHeader);
        }

        if current_clause.len() != 0 {
            instance.clauses.push(mem::take(&mut current_clause))
        }
        
        Ok(instance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clause_spanning_lines() {
        let f = DimacsFormat::parse_from_text("p cnf 3 1\n1 2\n3 0").unwrap();
        assert_eq!(f.clauses, vec![vec![1, 2, 3]]);
    }

    #[test]
    fn literal_out_of_range() {
        let err = DimacsFormat::parse_from_text("p cnf 1 1\n 2 0\n").unwrap_err();
        assert!(matches!(
            err,
            DimacsError::VarOutOfRange {
                line: 2,
                literal: 2,
                max: 1
            }
        ));
    }

    #[test]
    fn break_middle() {
        let f = DimacsFormat::parse_from_text("p cnf 2 2\n1 0 -2 0").unwrap();
        assert_eq!(f.clauses, vec![vec![1], vec![-2]])
    }

    #[test]
    fn carrier_and_comments() {
        let f = DimacsFormat::parse_from_text("c hi\n\np  cnf 2 1\n\t1   -2  0\r\n").unwrap();
        assert_eq!(f.clauses, vec![vec![1, -2]])
    }

    #[test]
    fn empty_clause() {
        let f = DimacsFormat::parse_from_text("p cnf 1 1\n0").unwrap();
        assert_eq!(f.clauses, vec![vec![]])
    }

    #[test]
    fn no_clauses() {
        let f = DimacsFormat::parse_from_text("p cnf 1 0").unwrap();
        assert_eq!(f.clauses.len(), 0)
    }

    #[test]
    fn normal_parsing() {
        let f = DimacsFormat::parse_from_text("p cnf 2 1\n1 2").unwrap();
        assert_eq!(f.clauses, vec![vec![1, 2]])
    }

    #[test]
    fn satlib_eof() {
        let f = DimacsFormat::parse_from_text("p cnf 1 1\n1 0\n%\n0").unwrap();
        assert_eq!(f.clauses, vec![vec![1]])
    }

    #[test]
    fn empty() {
        let err = DimacsFormat::parse_from_text("").unwrap_err();
        assert!(matches!(err, DimacsError::MissingHeader));
    }

    #[test]
    fn clause_first() {
        let err = DimacsFormat::parse_from_text("1 0\np cnf 1 1").unwrap_err();
        assert!(matches!(err, DimacsError::MissingHeader));
    }

    #[test]
    fn cnf_typo() {
        let err = DimacsFormat::parse_from_text("p dnf 1 1").unwrap_err();
        assert!(matches!(err, DimacsError::BadHeader { line: 1 }));
    }

    #[test]
    fn missing_variables() {
        let err = DimacsFormat::parse_from_text("p cnf x 1").unwrap_err();
        assert!(matches!(err, DimacsError::BadHeader { line: 1 }));
    }

    #[test]
    fn double_header() {
        let err = DimacsFormat::parse_from_text("p cnf 1 0\np cnf 1 0").unwrap_err();
        assert!(matches!(err, DimacsError::BadHeader { line: 2 }));
    }

    #[test]
    fn bad_literal() {
        let err = DimacsFormat::parse_from_text("p cnf 1 1\na 0").unwrap_err();
        assert!(matches!(
            err,
            DimacsError::BadLiteral {
                line: 2,
                ref token
            } if token == "a"
        ));
    }
}
