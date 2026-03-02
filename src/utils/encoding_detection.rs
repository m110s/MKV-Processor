use std::fs::File;
use std::io::Read;
use chardet::{detect, charset2encoding};

#[derive(Debug, Clone)]
pub struct EncodingVote {
    pub algorithm: &'static str,
    pub encoding: String,
    pub confidence: f32,
}

#[derive(Debug, Clone)]
pub struct EncodingDetectionResult {
    pub encoding: String,
    pub method: String,
    pub confidence: f32,
    pub algorithms_used: Vec<String>,
}

impl EncodingDetectionResult {
    fn new(encoding: String, method: String, confidence: f32) -> Self {
        Self {
            encoding,
            method,
            confidence,
            algorithms_used: Vec::new(),
        }
    }
    
    fn with_votes(encoding: String, method: String, confidence: f32, votes: Vec<EncodingVote>) -> Self {
        let algorithms_used: Vec<String> = votes.iter()
            .map(|v| v.algorithm.to_string())
            .collect();
            
        Self {
            encoding,
            method,
            confidence,
            algorithms_used,
        }
    }
}

/// Glavna funkcija za detekciju encoding-a SRT fajla - OPTIMIZOVANA sa FAILSAFE
pub fn detect_srt_encoding(file_path: &str) -> EncodingDetectionResult {
    println!("🔍 Starting OPTIMIZED encoding detection for: {}", file_path);
    
    // OPTIMIZACIJA: Čitamo početak fajla (2KB umesto 4KB)
    let sample_bytes = match read_sample_bytes(file_path, 2048) {
        Ok(bytes) => bytes,
        Err(e) => {
            println!("❌ Error reading file: {}", e);
            return EncodingDetectionResult::new(
                "cp1250".to_string(),
                "Fallback (file read error)".to_string(),
                0.0
            );
        }
    };
    
    if sample_bytes.is_empty() {
        println!("⚠️ File is empty");
        return EncodingDetectionResult::new(
            "utf-8".to_string(),
            "Default for empty file".to_string(),
            1.0
        );
    }
    
    let mut votes = Vec::new();
    
    // Algorithm 1: BOM Detection (najviši prioritet)
    if let Some(bom_result) = detect_bom(&sample_bytes) {
        votes.push(EncodingVote {
            algorithm: "BOM",
            encoding: bom_result.clone(),
            confidence: 1.0,
        });
        println!("✅ BOM detected: {}", bom_result);
        
        return EncodingDetectionResult::with_votes(
            bom_result,
            "BOM detection".to_string(),
            1.0,
            votes
        );
    }
    
    // Algorithm 2: Chardet library
    if let Some(chardet_result) = detect_with_chardet(&sample_bytes) {
        votes.push(chardet_result);
    }
    
    // Algorithm 3: OPTIMIZED byte pattern analysis
    if let Some(pattern_result) = detect_with_byte_patterns_optimized(&sample_bytes) {
        votes.push(pattern_result);
    }
    
    // Algorithm 4: OPTIMIZED validity test
    if let Some(validity_result) = detect_with_validity_test_optimized(&sample_bytes) {
        votes.push(validity_result);
    }
    
    // NOVI: Failsafe za nisku confidence - povećaj sample ako treba
    let initial_result = determine_consensus(votes.clone());
    
    // FAILSAFE: Ako je confidence < 0.7 i fajl je velik, pokušaj sa većim sample-om
    if initial_result.confidence < 0.7 && sample_bytes.len() >= 2048 {
        println!("⚠️ Low confidence ({:.2}), trying larger sample...", initial_result.confidence);
        
        if let Ok(larger_sample) = read_sample_bytes(file_path, 4096) {
            if larger_sample.len() > sample_bytes.len() {
                println!("🔍 Analyzing larger sample: {} bytes", larger_sample.len());
                
                let mut extended_votes = Vec::new();
                
                // Re-run algorithms with larger sample
                if let Some(chardet_result) = detect_with_chardet(&larger_sample) {
                    extended_votes.push(chardet_result);
                }
                
                if let Some(pattern_result) = detect_with_byte_patterns_extended(&larger_sample) {
                    extended_votes.push(pattern_result);
                }
                
                let extended_result = determine_consensus(extended_votes);
                
                // Ako je bolja confidence, koristi proširenu analizu
                if extended_result.confidence > initial_result.confidence {
                    println!("✅ Extended analysis improved confidence: {:.2} -> {:.2}", 
                             initial_result.confidence, extended_result.confidence);
                    return extended_result;
                }
            }
        }
    }
    
    // Determine consensus
    initial_result
}

/// Čita početak fajla do max_bytes
fn read_sample_bytes(file_path: &str, max_bytes: usize) -> Result<Vec<u8>, std::io::Error> {
    let mut file = File::open(file_path)?;
    let mut buffer = vec![0; max_bytes];
    let bytes_read = file.read(&mut buffer)?;
    buffer.truncate(bytes_read);
    Ok(buffer)
}

/// Detektuje BOM (Byte Order Mark) 
fn detect_bom(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 3 {
        return None;
    }
    
    // UTF-8 BOM: EF BB BF
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Some("utf-8".to_string());
    }
    
    // UTF-16 LE BOM: FF FE
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return Some("utf-16le".to_string());
    }
    
    // UTF-16 BE BOM: FE FF
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return Some("utf-16be".to_string());
    }
    
    None
}

/// Koristi chardet biblioteku
fn detect_with_chardet(bytes: &[u8]) -> Option<EncodingVote> {
    let (charset, confidence, _language) = detect(bytes);
    
    // Mapiranje chardet rezultata na naše encoding nazive
    let encoding = match charset.to_lowercase().as_str() {
        "windows-1250" | "cp1250" => "cp1250",
        "windows-1251" | "cp1251" => "cp1251", 
        "iso-8859-1" | "latin1" => "iso8859-1",
        "utf-8" => "utf-8",
        "ascii" => "utf-8", // ASCII je subset UTF-8
        _ => {
            // Za nepoznate charsets, pokušaj mapping preko charset2encoding
            charset2encoding(&charset)
        }
    };
    
    println!("🔍 Chardet: {} -> {} (confidence: {:.2})", charset, encoding, confidence);
    
    Some(EncodingVote {
        algorithm: "Chardet",
        encoding: encoding.to_string(),
        confidence,
    })
}

/// OPTIMIZED byte pattern analysis - FAST VERSION
fn detect_with_byte_patterns_optimized(bytes: &[u8]) -> Option<EncodingVote> {
    let mut cp1250_score: i32 = 0;
    let mut cp1251_score: i32 = 0;
    let mut latin1_score: i32 = 0;
    let mut utf8_score: i32 = 0;
    let mut utf8_sequences: i32 = 0;
    let mut invalid_utf8: i32 = 0;
    
    // OPTIMIZACIJA: Analiziraj samo prvih 1024 bajta ili manje
    let analysis_limit = bytes.len().min(1024);
    let sample_bytes = &bytes[..analysis_limit];
    
    println!("🔍 BytePattern OPTIMIZED: Analyzing {} bytes (limited from {})", 
             analysis_limit, bytes.len());
    
    let mut i = 0;
    while i < sample_bytes.len() {
        let byte = sample_bytes[i];
        
        match byte {
            // ASCII range - svi encoding-i
            0x00..=0x7F => {
                utf8_score += 1;
                cp1250_score += 1;
                cp1251_score += 1;
                latin1_score += 1;
            }
            
            // SPECIFIČNI CP1250 karakteri - VISOK PRIORITET
            0x9A => cp1250_score += 15, // š - JEDINSTVEN za CP1250
            0x9E => cp1250_score += 15, // ž - JEDINSTVEN za CP1250  
            0xF0 => cp1250_score += 15, // đ - JEDINSTVEN za CP1250
            0xE6 => cp1250_score += 12, // ć - VISOKA VEROVATNOĆA za CP1250
            0xE8 => cp1250_score += 12, // č - VISOKA VEROVATNOĆA za CP1250
            
            // SPECIFIČNI CP1251 karakteri - VISOK PRIORITET
            0xF2 => cp1251_score += 15, // т (cyrillic)
            0xF8 => cp1251_score += 15, // ш (cyrillic) 
            0xFB => cp1251_score += 15, // ћ (cyrillic)
            0xF7 => cp1251_score += 15, // ч (cyrillic)
            0xE4 => cp1251_score += 12, // д (cyrillic)
            0xE0 => cp1251_score += 12, // а (cyrillic)
            
            // Western European karakteri - specifično za ISO-8859-1
            0xC1 => latin1_score += 8,         // Á
            0xC9 => latin1_score += 8,         // É  
            0xCD => latin1_score += 8,         // Í
            0xD3 => latin1_score += 8,         // Ó
            0xDA => latin1_score += 8,         // Ú
            0xDD => latin1_score += 8,         // Ý
            
            // UTF-8 multi-byte sequences
            0xC0..=0xDF => {
                if i + 1 < sample_bytes.len() && (0x80..=0xBF).contains(&sample_bytes[i + 1]) {
                    utf8_sequences += 1;
                    utf8_score += 20; 
                    i += 1; // Skip next byte
                } else {
                    invalid_utf8 += 1;
                    latin1_score += 3;
                }
            }
            0xE0..=0xEF => {
                if i + 2 < sample_bytes.len() 
                    && (0x80..=0xBF).contains(&sample_bytes[i + 1])
                    && (0x80..=0xBF).contains(&sample_bytes[i + 2]) {
                    utf8_sequences += 1;
                    utf8_score += 25;
                    i += 2; // Skip next 2 bytes
                } else {
                    invalid_utf8 += 1;
                    latin1_score += 3;
                }
            }
            0xF0..=0xF7 => {
                if i + 3 < sample_bytes.len() 
                    && (0x80..=0xBF).contains(&sample_bytes[i + 1])
                    && (0x80..=0xBF).contains(&sample_bytes[i + 2])
                    && (0x80..=0xBF).contains(&sample_bytes[i + 3]) {
                    utf8_sequences += 1;
                    utf8_score += 30;
                    i += 3; // Skip next 3 bytes
                } else {
                    invalid_utf8 += 1;
                    latin1_score += 3;
                }
            }
            
            // Ostali extended karakteri
            0x80..=0xFF => {
                latin1_score += 2;
                cp1250_score += 1;
                cp1251_score += 1;
            }
        }
        
        i += 1;
    }
    
    // PENALIZUJ UTF-8 ako ima nevalidne sekvence
    if invalid_utf8 > 0 {
        let penalty = invalid_utf8 * 10;
        utf8_score = utf8_score.saturating_sub(penalty);
        println!("🔍 UTF-8 penalty: {} invalid sequences, score reduced by {}", invalid_utf8, penalty);
    }
    
    // BONUS za UTF-8 ako ima puno validnih sekvenci
    if utf8_sequences > 5 {
        utf8_score += utf8_sequences * 5;
        println!("🔍 UTF-8 bonus: {} valid sequences, score increased", utf8_sequences);
    }
    
    // Pronađi encoding sa najvećim score-om
    let max_score = cp1250_score.max(cp1251_score).max(latin1_score).max(utf8_score);
    
    if max_score <= 0 {
        return None;
    }
    
    let (encoding, score) = if utf8_score == max_score {
        ("utf-8", utf8_score)
    } else if cp1250_score == max_score {
        ("cp1250", cp1250_score)
    } else if cp1251_score == max_score {
        ("cp1251", cp1251_score)
    } else {
        ("iso8859-1", latin1_score)
    };
    
    // OPTIMIZOVANA confidence kalkulacija
    let total_significant_bytes = sample_bytes.iter().filter(|&&b| b > 0x7F).count().max(1);
    let confidence = (score as f32 / (total_significant_bytes * 5) as f32).min(1.0);
    
    println!("🔍 BytePattern OPTIMIZED: {} (score: {}, non-ASCII bytes: {}, confidence: {:.2})", 
             encoding, score, total_significant_bytes, confidence);
    println!("🔍 Scores breakdown: UTF-8={}, CP1250={}, CP1251={}, Latin1={}", 
             utf8_score, cp1250_score, cp1251_score, latin1_score);
    
    Some(EncodingVote {
        algorithm: "BytePattern", 
        encoding: encoding.to_string(),
        confidence,
    })
}

/// OPTIMIZED validity test - FAST VERSION
fn detect_with_validity_test_optimized(bytes: &[u8]) -> Option<EncodingVote> {
    // OPTIMIZACIJA: Analiziraj samo prvih 512 bajtova
    let analysis_limit = bytes.len().min(512);
    let sample_bytes = &bytes[..analysis_limit];
    
    let mut utf8_valid_chars = 0;
    let mut utf8_invalid_sequences = 0;
    let mut total_chars = 0;
    let mut non_ascii_chars = 0;
    
    let mut i = 0;
    while i < sample_bytes.len() {
        let byte = sample_bytes[i];
        total_chars += 1;
        
        match byte {
            // ASCII
            0x00..=0x7F => {
                utf8_valid_chars += 1;
                i += 1;
            }
            // UTF-8 2-byte
            0xC0..=0xDF => {
                non_ascii_chars += 1;
                if i + 1 < sample_bytes.len() && (0x80..=0xBF).contains(&sample_bytes[i + 1]) {
                    utf8_valid_chars += 1;
                    i += 2;
                } else {
                    utf8_invalid_sequences += 1;
                    i += 1;
                }
            }
            // UTF-8 3-byte  
            0xE0..=0xEF => {
                non_ascii_chars += 1;
                if i + 2 < sample_bytes.len() 
                    && (0x80..=0xBF).contains(&sample_bytes[i + 1])
                    && (0x80..=0xBF).contains(&sample_bytes[i + 2]) {
                    utf8_valid_chars += 1;
                    i += 3;
                } else {
                    utf8_invalid_sequences += 1;
                    i += 1;
                }
            }
            // UTF-8 4-byte
            0xF0..=0xF7 => {
                non_ascii_chars += 1;
                if i + 3 < sample_bytes.len() 
                    && (0x80..=0xBF).contains(&sample_bytes[i + 1])
                    && (0x80..=0xBF).contains(&sample_bytes[i + 2])
                    && (0x80..=0xBF).contains(&sample_bytes[i + 3]) {
                    utf8_valid_chars += 1;
                    i += 4;
                } else {
                    utf8_invalid_sequences += 1;
                    i += 1;
                }
            }
            _ => {
                non_ascii_chars += 1;
                i += 1;
            }
        }
    }
    
    if total_chars == 0 {
        return None;
    }
    
    // OPTIMIZOVANA logika za UTF-8
    let utf8_multibyte_chars = utf8_valid_chars - (total_chars - non_ascii_chars);
    
    if utf8_multibyte_chars > 0 && utf8_invalid_sequences == 0 {
        let utf8_confidence = if utf8_multibyte_chars > 10 {
            0.95
        } else if utf8_multibyte_chars > 3 {
            0.80
        } else {
            0.60
        };
        
        println!("🔍 ValidityTest OPTIMIZED: utf-8 (multibyte chars: {}, invalid: {}, confidence: {:.2})", 
                 utf8_multibyte_chars, utf8_invalid_sequences, utf8_confidence);
        
        return Some(EncodingVote {
            algorithm: "ValidityTest",
            encoding: "utf-8".to_string(),
            confidence: utf8_confidence,
        });
    }
    
    // OPTIMIZOVANA detekcija CP1250/CP1251
    let cp1250_indicators = sample_bytes.iter().filter(|&&b| matches!(b, 0x9A | 0x9E | 0xF0 | 0xE6 | 0xE8)).count();
    let cp1251_indicators = sample_bytes.iter().filter(|&&b| matches!(b, 0xF2 | 0xF8 | 0xFB | 0xF7)).count();
    
    if cp1250_indicators > cp1251_indicators && cp1250_indicators > 0 {
        let confidence = (cp1250_indicators as f32 / non_ascii_chars.max(1) as f32 * 0.8).min(0.85);
        println!("🔍 ValidityTest OPTIMIZED: cp1250 (indicators: {}, confidence: {:.2})", 
                 cp1250_indicators, confidence);
        
        return Some(EncodingVote {
            algorithm: "ValidityTest",
            encoding: "cp1250".to_string(),
            confidence,
        });
    }
    
    if cp1251_indicators > 0 {
        let confidence = (cp1251_indicators as f32 / non_ascii_chars.max(1) as f32 * 0.8).min(0.85);
        println!("🔍 ValidityTest OPTIMIZED: cp1251 (indicators: {}, confidence: {:.2})", 
                 cp1251_indicators, confidence);
        
        return Some(EncodingVote {
            algorithm: "ValidityTest",
            encoding: "cp1251".to_string(),
            confidence,
        });
    }
    
    println!("🔍 ValidityTest OPTIMIZED: no clear winner (analyzed {} bytes)", analysis_limit);
    
    None
}

/// FAILSAFE: Extended byte pattern analysis for uncertain cases
fn detect_with_byte_patterns_extended(bytes: &[u8]) -> Option<EncodingVote> {
    // Za failsafe, analiziraj do 2KB (umesto 1KB)
    let analysis_limit = bytes.len().min(2048);
    let sample_bytes = &bytes[..analysis_limit];
    
    println!("🔍 BytePattern EXTENDED: Analyzing {} bytes for failsafe", analysis_limit);
    
    let mut cp1250_score: i32 = 0;
    let mut cp1251_score: i32 = 0;
    let mut latin1_score: i32 = 0;
    let mut utf8_score: i32 = 0;
    let mut utf8_sequences: i32 = 0;
    let mut invalid_utf8: i32 = 0;
    
    let mut i = 0;
    while i < sample_bytes.len() {
        let byte = sample_bytes[i];
        
        match byte {
            0x00..=0x7F => {
                utf8_score += 1;
                cp1250_score += 1;
                cp1251_score += 1;
                latin1_score += 1;
            }
            
            // SPECIFIČNI CP1250 karakteri
            0x9A => cp1250_score += 15, // š
            0x9E => cp1250_score += 15, // ž  
            0xF0 => cp1250_score += 15, // đ
            0xE6 => cp1250_score += 12, // ć
            0xE8 => cp1250_score += 12, // č
            
            // SPECIFIČNI CP1251 karakteri
            0xF2 => cp1251_score += 15, // т
            0xF8 => cp1251_score += 15, // ш 
            0xFB => cp1251_score += 15, // ћ
            0xF7 => cp1251_score += 15, // ч
            0xE4 => cp1251_score += 12, // д
            0xE0 => cp1251_score += 12, // а
            
            // Western European karakteri
            0xC1 | 0xC9 | 0xCD | 0xD3 | 0xDA | 0xDD => latin1_score += 8,
            
            // UTF-8 multi-byte sequences
            0xC0..=0xDF => {
                if i + 1 < sample_bytes.len() && (0x80..=0xBF).contains(&sample_bytes[i + 1]) {
                    utf8_sequences += 1;
                    utf8_score += 20; 
                    i += 1;
                } else {
                    invalid_utf8 += 1;
                    latin1_score += 3;
                }
            }
            0xE0..=0xEF => {
                if i + 2 < sample_bytes.len() 
                    && (0x80..=0xBF).contains(&sample_bytes[i + 1])
                    && (0x80..=0xBF).contains(&sample_bytes[i + 2]) {
                    utf8_sequences += 1;
                    utf8_score += 25;
                    i += 2;
                } else {
                    invalid_utf8 += 1;
                    latin1_score += 3;
                }
            }
            0xF0..=0xF7 => {
                if i + 3 < sample_bytes.len() 
                    && (0x80..=0xBF).contains(&sample_bytes[i + 1])
                    && (0x80..=0xBF).contains(&sample_bytes[i + 2])
                    && (0x80..=0xBF).contains(&sample_bytes[i + 3]) {
                    utf8_sequences += 1;
                    utf8_score += 30;
                    i += 3;
                } else {
                    invalid_utf8 += 1;
                    latin1_score += 3;
                }
            }
            
            0x80..=0xFF => {
                latin1_score += 2;
                cp1250_score += 1;
                cp1251_score += 1;
            }
        }
        
        i += 1;
    }
    
    // Penalizacija i bonus isti kao u optimized verziji
    if invalid_utf8 > 0 {
        let penalty = invalid_utf8 * 10;
        utf8_score = utf8_score.saturating_sub(penalty);
    }
    
    if utf8_sequences > 5 {
        utf8_score += utf8_sequences * 5;
    }
    
    let max_score = cp1250_score.max(cp1251_score).max(latin1_score).max(utf8_score);
    
    if max_score <= 0 {
        return None;
    }
    
    let (encoding, score) = if utf8_score == max_score {
        ("utf-8", utf8_score)
    } else if cp1250_score == max_score {
        ("cp1250", cp1250_score)
    } else if cp1251_score == max_score {
        ("cp1251", cp1251_score)
    } else {
        ("iso8859-1", latin1_score)
    };
    
    let total_significant_bytes = sample_bytes.iter().filter(|&&b| b > 0x7F).count().max(1);
    let confidence = (score as f32 / (total_significant_bytes * 5) as f32).min(1.0);
    
    println!("🔍 BytePattern EXTENDED: {} (score: {}, confidence: {:.2})", 
             encoding, score, confidence);
    
    Some(EncodingVote {
        algorithm: "BytePattern-Extended", 
        encoding: encoding.to_string(),
        confidence,
    })
}

/// Određuje consensus na osnovu svih vote-ova
fn determine_consensus(votes: Vec<EncodingVote>) -> EncodingDetectionResult {
    if votes.is_empty() {
        println!("🔄 No votes, using fallback");
        return EncodingDetectionResult::new(
            "cp1250".to_string(),
            "Fallback (no detection possible)".to_string(),
            0.0
        );
    }
    
    // Weighted voting system
    let mut weighted_scores: std::collections::HashMap<String, f32> = std::collections::HashMap::new();
    
    for vote in &votes {
        let weight = match vote.algorithm {
            "BOM" => 1.0,           // Najviši prioritet
            "Chardet" => 0.8,       // Visok prioritet
            "BytePattern" => 0.6,   // Srednji prioritet
            "ValidityTest" => 0.5,  // Najniži prioritet
            _ => 0.4,
        };
        
        let weighted_score = vote.confidence * weight;
        *weighted_scores.entry(vote.encoding.clone()).or_insert(0.0) += weighted_score;
        
        println!("🗳️ Vote: {} -> {} (conf: {:.2}, weight: {:.1}, score: {:.2})", 
                vote.algorithm, vote.encoding, vote.confidence, weight, weighted_score);
    }
    
    // Pronađi encoding sa najvišim weighted score-om
    let best_encoding = weighted_scores.iter()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
        .map(|(encoding, score)| (encoding.clone(), *score));
    
    match best_encoding {
        Some((encoding, _score)) => {
            // Check if we have strong consensus (multiple algorithms agree)
            let votes_for_winner = votes.iter()
                .filter(|v| v.encoding == encoding)
                .count();
            
            let method = if votes_for_winner >= 2 {
                format!("Consensus ({} algorithms)", votes_for_winner)
            } else {
                votes.iter()
                    .find(|v| v.encoding == encoding)
                    .map(|v| format!("{} detection", v.algorithm))
                    .unwrap_or_else(|| "Unknown method".to_string())
            };
            
            // Calculate confidence based on consensus strength and individual confidences
            let avg_confidence_for_winner: f32 = votes.iter()
                .filter(|v| v.encoding == encoding)
                .map(|v| v.confidence)
                .sum::<f32>() / votes_for_winner as f32;
            
            let consensus_bonus = if votes_for_winner >= 3 {
                0.2  // Bonus za 3+ algoritma
            } else if votes_for_winner >= 2 {
                0.1  // Mali bonus za 2 algoritma
            } else {
                0.0  // Bez bonusa za 1 algoritam
            };
            
            let confidence = (avg_confidence_for_winner + consensus_bonus).min(1.0);
            
            println!("✅ OPTIMIZED Consensus: {} (method: {}, confidence: {:.2})", encoding, method, confidence);
            
            EncodingDetectionResult::with_votes(encoding, method, confidence, votes)
        }
        None => {
            println!("🔄 No consensus, using fallback");
            EncodingDetectionResult::with_votes(
                "cp1250".to_string(),
                "Fallback (no consensus)".to_string(),
                0.0,
                votes
            )
        }
    }
}
